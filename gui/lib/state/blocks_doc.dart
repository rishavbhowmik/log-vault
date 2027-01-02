// Blocks that are edited and saved together: undo, saving, suggestions, and
// every change of them. Nothing here knows how they look, or which keys there
// are.
import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../src/rust/api.dart' as rust;
import '../src/rust/api.dart';
import 'docs.dart';
import 'linked_text.dart';
import 'options.dart';
import 'page_doc.dart';

/// One block on screen, with its own text field.
class BlockRow {
  BlockRow(this.id, this.depth, String text, Docs docs)
    : text = LinkedText(docs.targets, text: text),
      seen = text;

  final String id;
  int depth;
  final LinkedText text;
  final focus = FocusNode();

  /// Where the suggestions hang.
  final place = LayerLink();

  /// The text the page last knew of, to tell typing from a cursor move.
  String seen;

  /// What was selected before the last change of its text.
  var selected = const TextSelection.collapsed(offset: -1);

  /// Whether it is a finished task. Read again only for another text.
  bool get done {
    if (_doneOf != text.text) _done = isDone(text: _doneOf = text.text);
    return _done;
  }

  String? _doneOf;
  bool _done = false;

  void dispose() {
    text.dispose();
    focus.dispose();
  }
}

/// What can be chosen for the link being typed.
class Suggestions {
  Suggestions(this.row, this.typing);

  final BlockRow row;
  final Typing typing;
  List<String> pages = const [];
  List<TextFound> blocks = const [];
  List<StoredFile> files = const [];
  bool onlyHot = false;
  int selected = 0;

  /// For pages the last one is `+ New page`. Pages offered beside blocks come
  /// before them.
  int get length => switch (typing.kind) {
    LinkKind.page => pages.length + 1,
    LinkKind.block => pages.length + blocks.length,
    LinkKind.file => files.length,
    LinkKind.web => 0,
  };

  /// The chosen page, unless it is a new one.
  String? get page => typing.kind == LinkKind.file || selected >= pages.length
      ? null
      : pages[selected];

  TextFound? get block => typing.kind == LinkKind.block && page == null
      ? blocks[selected - pages.length]
      : null;
}

/// The page at one moment, and where the cursor was: one step of undo.
class Moment {
  Moment(this.blocks, this.cursorId, this.cursorAt);

  final List<({String id, int depth, String text})> blocks;
  final String? cursorId;
  final int cursorAt;
}

enum Edit { typing, deleting, shape }

/// The undo steps of a page and of the linked blocks shown on it: one list,
/// as the page reads as one text. A step is how those blocks were before.
class Steps {
  /// As many as the terminal app keeps.
  static const most = 1000;

  final back = <({BlocksDoc doc, Moment was})>[];
  final forth = <({BlocksDoc doc, Moment was})>[];

  /// Steps were dropped, because the text was changed in another place.
  bool stale = false;

  void add(BlocksDoc doc, Moment was) {
    back.add((doc: doc, was: was));
    if (back.length > most) back.removeAt(0);
    forth.clear();
  }

  void forget(BlocksDoc doc) {
    back.removeWhere((step) => step.doc == doc);
    forth.removeWhere((step) => step.doc == doc);
  }
}

/// Blocks that are edited and saved together: a page's own ones, or one
/// linked block of another page with its children.
abstract class BlocksDoc extends ChangeNotifier {
  BlocksDoc(this.docs);

  static const pauseLength = Duration(milliseconds: 800);

  final Docs docs;
  Vault get vault => docs.vault;

  /// The page the blocks are stored on.
  String get source;

  /// Reads the blocks again. Null if they are gone.
  Future<List<PageBlock>?> read();

  /// Stores the blocks. False if there is no place for them any more.
  Future<bool> store(List<PageBlock> blocks);

  bool loaded = false;
  bool disposed = false;

  /// The texts as they are in the database, by the id of the block.
  Map<String, String> base = {};

  /// Changes on every key, so it is apart from the blocks.
  final status = ValueNotifier('');

  final suggestions = ValueNotifier<Suggestions?>(null);
  int asked = 0;

  List<BlockRow> rows = [];
  Timer? pause;
  Future<void> saving = Future.value();
  bool dirty = false;

  /// Shared by all blocks on one page.
  Steps get steps;

  /// These blocks after the last change.
  Moment now = Moment(const [], null, 0);

  /// What is being done, if the next change still belongs to the same step.
  Edit? run;

  /// The page itself changes texts and cursors: no step of undo.
  bool quiet = false;

  @override
  void dispose() {
    disposed = true;
    steps.forget(this);
    pause?.cancel();
    for (final row in rows) {
      row.dispose();
    }
    status.dispose();
    suggestions.dispose();
    super.dispose();
  }

  BlockRow newRow(String id, int depth, String text) {
    final row = BlockRow(id, depth, text, docs);
    row.text.addListener(() => heard(row));
    row.focus.addListener(() {
      if (row.focus.hasFocus) {
        docs.nowIn(this);
      } else if (suggestions.value?.row == row) {
        suggestions.value = null;
      }
    });
    return row;
  }

  void start(List<PageBlock> blocks) {
    base = {for (final b in blocks) b.id: b.text};
    rows = [for (final b in blocks) newRow(b.id, b.depth, b.text)];
    if (rows.isEmpty) rows.add(newRow(newBlockId(), 0, ''));
    now = moment(rows.last, rows.last.text.text.length);
    loaded = true;
    docs.want(this);
    notifyListeners();
  }

  /// The blocks were changed in another place: shows them as they are now.
  /// False if they are gone.
  Future<bool> reload() async {
    final fresh = await read();
    if (fresh != null) await docs.know(fresh);
    if (disposed || !loaded) return true;
    if (fresh == null) return false;
    // What was typed here since, in blocks that are still there, stays.
    final typed = {
      if (dirty)
        for (final row in rows)
          if (base[row.id] case final was? when was != row.text.text)
            row.id: row.text.text,
    };
    base = {for (final b in fresh) b.id: b.text};
    final blocks = [
      for (final b in fresh)
        (id: b.id, depth: b.depth, text: typed[b.id] ?? b.text),
    ];
    if (blocks.isEmpty) blocks.add((id: rows.last.id, depth: 0, text: ''));
    // Empty blocks at the end are only on screen.
    final shown = now.blocks.toList();
    while (shown.length > blocks.length && shown.last.text.trim().isEmpty) {
      shown.removeLast();
    }
    if (listEquals(blocks, shown)) return true;
    // Its steps would bring back what was changed elsewhere.
    steps
      ..forget(this)
      ..stale = true;
    run = null;
    docs.pageOf(this)?.lastIn = null;
    now = Moment(blocks, now.cursorId, now.cursorAt);
    place(blocks);
    docs.want(this);
    notifyListeners();
    return true;
  }

  /// Puts the cursor in an empty block at the end, and makes one if needed.
  void writeAtEnd() {
    if (!loaded) return;
    if (rows.last.text.text.trim().isEmpty) {
      return focusRow(rows.last, rows.last.text.text.length);
    }
    // Not stored while it is empty, so it is no change and no step of undo.
    final row = newRow(newBlockId(), 0, '');
    rows.add(row);
    now = moment(row, 0);
    run = null;
    focusRow(row, 0);
    notifyListeners();
  }

  // ---- Undo ----

  Moment moment(BlockRow? cursor, int at) => Moment(
    [
      for (final row in rows)
        (id: row.id, depth: row.depth, text: row.text.text),
    ],
    cursor?.id,
    at,
  );

  /// These blocks, but `row` has another text.
  Moment momentWith(BlockRow row, String text, int at) => Moment(
    [
      for (final block in now.blocks)
        block.id == row.id
            ? (id: block.id, depth: block.depth, text: text)
            : block,
    ],
    row.id,
    at,
  );

  /// A field's text or cursor changed.
  void heard(BlockRow row) {
    final selected = row.text.selection;
    final was = row.selected;
    row.selected = selected;
    if (quiet) return;
    final text = row.text.text;
    final at = selected.end;
    if (text == row.seen) {
      if (at >= 0 && (now.cursorId != row.id || now.cursorAt != at)) {
        // The cursor moved: what is typed next is a new step.
        run = null;
        now = Moment(now.blocks, row.id, at);
        suggestions.value = null;
      }
      return;
    }
    var old = row.seen;
    row.seen = text;
    if (was.isValid && !was.isCollapsed && was.end <= old.length) {
      final (before, after) = (was.textBefore(old), was.textAfter(old));
      final rest = before + after;
      if (text.length > rest.length &&
          text.startsWith(before) &&
          text.endsWith(after)) {
        // Typed over what was selected: taking that away is its own step.
        steps.add(this, now);
        now = momentWith(row, rest, was.start);
        run = null;
        old = rest;
      }
    }
    if (_marker(row, old, at)) return;
    final kind = text.length < old.length ? Edit.deleting : Edit.typing;
    edited(kind, row, at < 0 ? text.length : at);
    suggest(row, at);
  }

  /// If a `- ` was just typed at the start of a line: a new block.
  bool _marker(BlockRow row, String old, int at) {
    final text = row.text.text;
    if (at < 2 || text.length != old.length + 1) return false;
    if (text.substring(at - 2, at) != '- ') return false;
    if (text.replaceRange(at - 1, at, '') != old) return false;
    final index = rows.indexOf(row);
    final before = blocks;
    before[index] = PageBlock(id: row.id, depth: row.depth, text: old);
    final changed = typedMarker(blocks: before, row: index, at: at - 1);
    if (changed == null) return false;
    shape(changed);
    return true;
  }

  /// Notes a change that was just made, with the cursor after it. Changes of
  /// one kind in a row, without a pause, are one step.
  void edited(Edit kind, BlockRow cursor, int at) {
    if (kind == Edit.shape || kind != run) steps.add(this, now);
    steps.forth.clear();
    run = kind == Edit.shape ? null : kind;
    now = moment(cursor, at);
    changed();
    // Typing changes no row but its own, and that one draws itself.
    if (kind == Edit.shape) {
      suggestions.value = null;
      notifyListeners();
    }
  }

  /// Writes the text of a block, as the app and not as if it was typed.
  void write(BlockRow row, String text, int at, Edit kind) {
    quiet = true;
    row.text.write(
      TextEditingValue(
        text: text,
        selection: TextSelection.collapsed(offset: at),
      ),
    );
    row.seen = text;
    quiet = false;
    suggestions.value = null;
    asked++;
    edited(kind, row, at);
    docs.want(this);
  }

  void undo() {
    if (steps.back.isNotEmpty) return _step(steps.back, steps.forth);
    if (steps.stale) docs.tell(nothingToUndo());
    steps.stale = false;
  }

  void redo() => _step(steps.forth, steps.back);

  /// The step may be one of another box of the page.
  static void _step(
    List<({BlocksDoc doc, Moment was})> from,
    List<({BlocksDoc doc, Moment was})> to,
  ) {
    if (from.isEmpty) return;
    final (:doc, :was) = from.removeLast();
    to.add((doc: doc, was: doc.now));
    doc._goTo(was);
  }

  void _goTo(Moment was) {
    now = was;
    run = null;
    suggestions.value = null;
    place(was.blocks);
    final cursor = rows.where((row) => row.id == was.cursorId).firstOrNull;
    if (cursor != null) focusRow(cursor, was.cursorAt);
    changed();
    notifyListeners();
  }

  /// Makes the rows show these blocks. A block that stays keeps its field.
  void place(List<({String id, int depth, String text})> blocks) {
    quiet = true;
    final old = {for (final row in rows) row.id: row};
    rows = [
      for (final block in blocks)
        (old.remove(block.id) ?? newRow(block.id, block.depth, block.text))
          ..depth = block.depth,
    ];
    for (final (index, block) in blocks.indexed) {
      final row = rows[index];
      if (row.text.text != block.text) row.text.text = block.text;
      row.seen = block.text;
    }
    quiet = false;
    afterFrame(() {
      for (final row in old.values) {
        row.dispose();
      }
    });
  }

  // ---- Saving ----

  /// Saves shortly after the last change, as the terminal app does.
  void changed() {
    dirty = true;
    pause?.cancel();
    pause = Timer(pauseLength, () {
      run = null;
      save();
    });
    status.value = 'Typing…';
  }

  /// Without text and only waiting to be left. See [LinkedDoc].
  bool get waits => false;

  /// Saves what is unsaved. `leaving` is when the page is left.
  Future<void> save({bool leaving = false}) => docs.inOrder(() async {
    if (disposed || !dirty || (waits && !leaving)) return;
    pause?.cancel();
    dirty = false;
    final blocks = this.blocks;
    try {
      final kept = await store(blocks);
      base = {for (final b in blocks) b.id: b.text};
      if (!disposed && !dirty) {
        status.value = kept ? 'Saved' : 'That no longer exists';
      }
      docs.want(this);
      if (kept) await docs.changed(this);
    } catch (problem) {
      dirty = true;
      if (!disposed) status.value = "Couldn't save: $problem";
    }
  });

  // ---- Suggestions ----

  /// Opens, updates or closes the suggestions for the link at the cursor.
  Future<void> suggest(BlockRow row, int at) async {
    final mine = ++asked;
    final text = row.text.text;
    final found = at < 0 || !text.contains(RegExp(r'\[\[|#|\(\('))
        ? null
        : typing(text: text, at: at);
    if (found == null) {
      suggestions.value = null;
      return;
    }
    final next = Suggestions(row, found);
    // The old rows stay until the answer comes, so the list doesn't flicker.
    final old = suggestions.value;
    if (old != null &&
        old.typing.kind == found.kind &&
        old.typing.labelled == found.labelled) {
      next
        ..pages = old.pages
        ..blocks = old.blocks
        ..files = old.files
        ..onlyHot = old.onlyHot;
    }
    if (found.kind == LinkKind.page && found.query.isEmpty) {
      next.pages = docs.recent.take(6).toList();
      suggestions.value = next;
      return;
    }
    suggestions.value = next;
    try {
      final answer = Suggestions(row, found);
      switch (found.kind) {
        case LinkKind.page:
          answer.pages = await vault.suggestPages(query: found.query);
        case LinkKind.block:
          final (query, inside) = (found.query, row.id);
          final offers = found.labelled
              ? await vault.suggestTargets(
                  query: query,
                  inside: inside,
                  recent: docs.recent,
                )
              : await vault.suggestBlocks(query: query, inside: inside);
          answer
            ..pages = offers.pages
            ..blocks = offers.blocks
            ..onlyHot = offers.onlyHot;
        case LinkKind.file:
          answer.files = await vault.suggestFiles(query: found.query);
        case LinkKind.web:
          break;
      }
      if (disposed || mine != asked || suggestions.value != next) return;
      answer.selected = next.selected.clamp(0, math.max(0, answer.length - 1));
      suggestions.value = answer;
    } catch (_) {
      if (!disposed && mine == asked) suggestions.value = null;
    }
  }

  void choose(int selected) {
    final open = suggestions.value;
    if (open == null) return;
    suggestions.value = Suggestions(open.row, open.typing)
      ..pages = open.pages
      ..blocks = open.blocks
      ..files = open.files
      ..onlyHot = open.onlyHot
      ..selected = selected.clamp(0, math.max(0, open.length - 1));
  }

  /// Writes the chosen link over what was typed of it.
  void accept() {
    final open = suggestions.value;
    suggestions.value = null;
    asked++;
    if (open == null) return;
    final row = open.row;
    final (kind, selected) = (open.typing.kind, open.selected);
    final block = open.block;
    final file = kind == LinkKind.file ? open.files[selected] : null;
    final done = complete(
      text: row.text.text,
      at: row.text.selection.end,
      page: open.page,
      block: block?.block,
      file: file?.id,
    );
    if (done == null) return;
    if (block != null) {
      // Shown at once. The text is read below, in case it differs.
      docs.targets.value = {
        ...docs.targets.value,
        block.block: block.text.trim().split('\n').first,
      };
      docs.read([block.block]);
    }
    if (file != null) {
      docs.targets.value = {...docs.targets.value, file.id: file.name};
    }
    write(row, done.text, done.cursor, Edit.shape);
  }

  // ---- Changing blocks ----

  void afterFrame(VoidCallback then) =>
      WidgetsBinding.instance.addPostFrameCallback((_) => then());

  /// Puts the cursor in a block. Its field may only be there next frame.
  void focusRow(BlockRow row, int at) {
    afterFrame(() => _focus(row, at));
    WidgetsBinding.instance.scheduleFrame();
  }

  void _focus(BlockRow row, int at) {
    if (disposed || !rows.contains(row)) return;
    quiet = true;
    row.focus.requestFocus();
    row.text.selection = TextSelection.collapsed(
      offset: at.clamp(0, row.text.text.length),
    );
    quiet = false;
    run = null;
    // Undo comes back to here.
    now = Moment(now.blocks, row.id, row.text.selection.end);
  }

  // The rules for the tree of blocks are in Rust, for all apps. Here they are
  // only asked for, and the answer is put on screen.

  List<PageBlock> get blocks => [
    for (final row in rows)
      PageBlock(id: row.id, depth: row.depth, text: row.text.text),
  ];

  /// Shows a change of the tree, as one step of undo. The cursor goes where
  /// the change says, or stays at `at`.
  void shape(Changed? changed, {int? at}) {
    if (changed == null) return;
    final row = _show(changed);
    asked++;
    docs.want(this);
    focusRow(row, at ?? changed.at);
    edited(Edit.shape, row, at ?? changed.at);
  }

  /// The row the change is about.
  BlockRow _show(Changed changed) {
    place([
      for (final b in changed.blocks) (id: b.id, depth: b.depth, text: b.text),
    ]);
    return rows[changed.row];
  }

  /// Puts a stored file at the end of a block, or in a block of its `own`
  /// below that one. Without a block, in one at the end of the page: the
  /// empty one there, or its `own`, above an empty one. The
  /// cursor stays where it is. With a `label`, that is shown and not the
  /// name. Gives the block the file is in.
  BlockRow addFile(
    String id,
    BlockRow? row, {
    bool own = false,
    String label = '',
  }) {
    final file = withLabel(
      link: fileReference(id: id),
      label: label,
    )!;
    BlockRow fill(BlockRow row, String text) {
      final (selection, was) = (row.text.selection, now);
      write(row, text, text.length, Edit.shape);
      now = Moment(now.blocks, was.cursorId, was.cursorAt);
      quiet = true;
      row.text.selection = selection;
      quiet = false;
      return row;
    }

    if (row == null || !rows.contains(row)) {
      final last = rows.last;
      final empty = last.text.text.trim().isEmpty;
      if (empty && !own) return fill(last, file);
      final added = newRow(newBlockId(), 0, '');
      // A nested one can't be below it: it would become its child.
      rows.insert(rows.length - (empty && last.depth == 0 ? 1 : 0), added);
      return fill(added, file);
    }
    if (!own) {
      final old = row.text.text;
      final text = old.isEmpty || old.endsWith(' ') || old.endsWith('\n')
          ? '$old$file'
          : '$old $file';
      // Not at the end of code: there it would be no reference.
      if (LinkedText.linksIn(text).any((link) => link.target == id)) {
        return fill(row, text);
      }
    }
    final below = rust.openBelow(blocks: blocks, row: rows.indexOf(row))!;
    return fill(_show(below), file);
  }

  /// The row after `index` and all its children.
  int subtreeEnd(int index) => rust.subtreeEnd(
    depths: Uint32List.fromList([for (final row in rows) row.depth]),
    row: index,
  );

  Changed? moved(int index, {required bool deeper}) =>
      moveBlock(blocks: blocks, row: index, deeper: deeper);

  void move(int index, {required bool deeper}) =>
      shape(moved(index, deeper: deeper), at: rows[index].text.selection.end);

  void enter(BlockRow row) {
    final selected = row.text.selection;
    if (!selected.isValid) return;
    // What is selected makes room first, as a step of its own.
    if (!selected.isCollapsed) put(row, selected, '');
    final at = selected.start;
    shape(rust.enter(blocks: blocks, row: rows.indexOf(row), at: at));
  }

  void joinUp(int index) => shape(rust.joinUp(blocks: blocks, row: index));

  /// Deletes a block and those under it, as one step of undo.
  void delete(int index) {
    final end = subtreeEnd(index);
    // There is always a block to write in: the last one is only emptied.
    if (end - index == rows.length) {
      final row = rows.first;
      quiet = true;
      row.text.text = row.seen = '';
      quiet = false;
      index = 1;
    }
    final gone = rows.sublist(index, end);
    rows.removeRange(index, end);
    afterFrame(() {
      for (final row in gone) {
        row.dispose();
      }
    });
    final next = rows[math.max(0, index - 1)];
    focusRow(next, next.text.text.length);
    edited(Edit.shape, next, next.text.text.length);
  }

  // ---- Copying ----

  void copy(BlockRow row, TextSelection selected) =>
      docs.copy(selected.textInside(row.text.text));

  void copyReference(BlockRow row) {
    // An empty block may not be stored, so nothing can point at it.
    if (row.text.text.trim().isEmpty) {
      return docs.tell("An empty block can't be referred to");
    }
    docs.copy(blockReference(id: row.id));
    docs.tell('Copied a reference to this block');
  }

  void cut(BlockRow row, TextSelection selected) {
    copy(row, selected);
    put(row, selected, '');
  }

  Future<void> paste(BlockRow row, TextSelection selected) async {
    final text = await docs.copied;
    final index = rows.indexOf(row);
    final old = row.text.text;
    if (text == null || disposed || index < 0) return;
    if (selected.end > old.length) return;
    // What is selected makes room first, as a step of its own.
    if (!selected.isCollapsed) put(row, selected, '');
    insert(row, selected.start, text);
  }

  /// Puts text into a block. Its `- ` lines become blocks.
  void insert(BlockRow row, int at, String text) => shape(
    rust.paste(blocks: blocks, row: rows.indexOf(row), at: at, text: text),
  );

  /// A new line in the block.
  void breakLine(BlockRow row) {
    final selected = row.text.selection;
    if (!selected.isValid) return;
    if (!selected.isCollapsed) put(row, selected, '');
    insert(row, selected.start, '\n');
  }

  /// The block in its next task state.
  void nextTask(BlockRow row) {
    if (!options.value.tasks) return docs.tell(tasksOff());
    final text = row.text.text;
    final at = row.text.selection.extentOffset.clamp(0, text.length);
    final next = rust.nextTask(text: text, at: at);
    write(row, next.text, next.cursor, Edit.shape);
  }

  /// Deletes from the cursor to the end of its line, or the line break there.
  void deleteToLineEnd(BlockRow row) {
    final text = row.text.text;
    final at = row.text.selection.extentOffset;
    if (at < 0 || at >= text.length) return;
    final line = text.indexOf('\n', at);
    final end = switch (line) {
      -1 => text.length,
      _ when line == at => at + 1,
      _ => line,
    };
    write(row, text.replaceRange(at, end, ''), at, Edit.deleting);
  }

  /// Writes over what is selected: one step of undo.
  void put(BlockRow row, TextSelection selected, String text) {
    final old = row.text.text;
    if (selected.end > old.length) return;
    final at = selected.start + text.length;
    run = null;
    row.selected = TextSelection.collapsed(offset: at);
    row.text.write(
      TextEditingValue(
        text: selected.textBefore(old) + text + selected.textAfter(old),
        selection: TextSelection.collapsed(offset: at),
      ),
    );
    run = null;
    suggestions.value = null;
    asked++;
    docs.want(this);
    focusRow(row, at);
  }

  /// The link with another text of its own, or without one. Null if it can't
  /// have that text.
  String? labelled(BlockRow row, LinkSpan link, String label) => withLabel(
    link: row.text.text.substring(link.start, link.end),
    label: label,
  );

  /// The keys and the Edit menu: the block with the cursor. With nothing
  /// selected, a copy is a reference to the block.
  void copyHere({required bool cutting}) {
    final row = rows.where((row) => row.focus.hasFocus).firstOrNull;
    if (row == null) return;
    final selected = row.text.selection;
    if (selected.isValid && !selected.isCollapsed) {
      cutting ? cut(row, selected) : copy(row, selected);
    } else if (!cutting) {
      copyReference(row);
    }
  }

  void pasteHere() {
    final row = rows.where((row) => row.focus.hasFocus).firstOrNull;
    if (row != null && row.text.selection.isValid) {
      paste(row, row.text.selection);
    }
  }
}
