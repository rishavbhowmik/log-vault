// Open pages: their blocks, undo and saving. Nothing here knows how they look.
import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;

import 'caret.dart';
import 'pictures.dart';
import 'src/rust/api.dart' as rust;
import 'src/rust/api.dart';

/// A text field's text. Links have another colour, a reference to a block is
/// shown as the first line of that block, and one to a file as its name. A link
/// with its own text, `[text]((…))`, is shown as that text.
///
/// Such a reference looks the same whether the block is written in or not, so
/// no line moves when the cursor comes. For the cursor it is one character.
class LinkedText extends TextEditingController {
  LinkedText(this.targets, {super.text});

  /// What the references show, by the id of the block or file. See
  /// [Docs.targets].
  final ValueNotifier<Map<String, String>> targets;

  String? _read;
  List<LinkSpan> _links = const [];

  List<LinkSpan> get spans => _spansOf(text);

  List<LinkSpan> _spansOf(String text) {
    if (_read != text) {
      _read = text;
      _links = linksIn(text);
    }
    return _links;
  }

  static List<LinkSpan> linksIn(String text) =>
      // Nearly every text: nothing to look for.
      text.contains(RegExp(r'\[\[|#|\(\(|://|LATER|TODO|DOING|DONE'))
      ? links(text: text)
      : const [];

  /// The link the character at `at` is part of, or that ends there.
  LinkSpan? linkAt(int at) =>
      spans.where((link) => link.start <= at && at <= link.end).firstOrNull;

  /// What a link shows in place of its text. Null if it is shown as written.
  String? shown(LinkSpan link) {
    if (link.label case final label?) return label;
    if (!_hasTarget(link)) return null;
    final target = targets.value[link.target];
    return target == null || target.isEmpty ? null : target;
  }

  /// Whether what a link points at was looked for and is not there.
  bool gone(LinkSpan link) =>
      _hasTarget(link) && targets.value[link.target] == '';

  @override
  set value(TextEditingValue next) => super.value = _whole(next);

  /// Takes a text the app has made as it is. In [value] a change inside a
  /// link counts as typed, and takes the whole link away.
  void write(TextEditingValue next) => super.value = next;

  /// Keeps the cursor out of a reference, and deletes one only as a whole.
  TextEditingValue _whole(TextEditingValue next) {
    final old = value;
    if (!next.selection.isValid) return next;
    if (next.text != old.text) {
      final spans = _spansOf(old.text).where((link) => shown(link) != null);
      if (spans.isNotEmpty) next = _deleteWhole(old.text, spans, next);
    }
    final spans = _spansOf(next.text).where((link) => shown(link) != null);
    if (spans.isEmpty) return next;
    int out(int at, int from) {
      for (final link in spans) {
        if (at <= link.start || at >= link.end) continue;
        if (from <= link.start) return link.end;
        if (from >= link.end) return link.start;
        return at - link.start < link.end - at ? link.start : link.end;
      }
      return at;
    }

    final (base, extent) = (
      next.selection.baseOffset,
      next.selection.extentOffset,
    );
    final to = out(extent, old.selection.extentOffset);
    final from = base == extent
        ? to
        : out(base, extent > base ? next.text.length : 0);
    final start = base == extent || from == base
        ? from
        // The start of a selection takes in all of the reference.
        : spans
              .where((link) => link.start < base && base < link.end)
              .map((link) => extent > base ? link.start : link.end)
              .first;
    if (to == extent && start == base) return next;
    return next.copyWith(
      selection: next.selection.copyWith(baseOffset: start, extentOffset: to),
    );
  }

  /// If the change took away a part of a reference, takes away the rest too.
  TextEditingValue _deleteWhole(
    String old,
    Iterable<LinkSpan> spans,
    TextEditingValue next,
  ) {
    // What is after the cursor was not changed. The rest is compared.
    final cursor = next.selection.end;
    final after = next.text.substring(cursor);
    if (!old.endsWith(after)) return next;
    var end = old.length - after.length;
    var start = 0;
    while (start < math.min(cursor, end) && old[start] == next.text[start]) {
      start++;
    }
    final written = next.text.substring(start, cursor);
    if (start == end) return next;
    var part = false;
    for (final link in spans) {
      if (link.start >= end || link.end <= start) continue;
      if (start <= link.start && link.end <= end) continue;
      part = true;
      start = math.min(start, link.start);
      end = math.max(end, link.end);
    }
    if (!part) return next;
    return TextEditingValue(
      text: old.substring(0, start) + written + old.substring(end),
      selection: TextSelection.collapsed(offset: start + written.length),
    );
  }

  @override
  TextSpan buildTextSpan({
    required BuildContext context,
    TextStyle? style,
    required bool withComposing,
  }) {
    final colors = Theme.of(context).colorScheme;
    final parts = <InlineSpan>[];
    final typed = withComposing && value.isComposingRangeValid
        ? value.composing
        : TextRange.empty;
    // What an input method is still writing is underlined.
    void write(int from, int to, [TextStyle? style]) {
      final cuts = [
        from,
        if (typed.isValid)
          for (final at in [typed.start, typed.end])
            if (from < at && at < to) at,
        to,
      ];
      for (var i = 0; i + 1 < cuts.length; i++) {
        final inside =
            typed.isValid && typed.start <= cuts[i] && cuts[i + 1] <= typed.end;
        const line = TextStyle(decoration: TextDecoration.underline);
        parts.add(
          TextSpan(
            text: text.substring(cuts[i], cuts[i + 1]),
            style: inside ? (style?.merge(line) ?? line) : style,
          ),
        );
      }
    }

    var done = 0;
    for (final link in spans) {
      if (link.start < done) continue;
      if (done < link.start) write(done, link.start);
      done = link.end;
      final target = shown(link);
      if (target == null) {
        final color = _hasTarget(link) ? colors.outline : colors.primary;
        write(link.start, link.end, TextStyle(color: color));
        continue;
      }
      final color = gone(link) ? colors.outline : colors.primary;
      // The field counts characters, so there must be as many as are stored:
      // the box is the last one, and the others take no room.
      parts.add(
        TextSpan(
          text: '\u2060' * (link.end - link.start - 1),
          style: const TextStyle(fontSize: 0.01, letterSpacing: 0),
        ),
      );
      parts.add(
        WidgetSpan(
          alignment: PlaceholderAlignment.baseline,
          baseline: TextBaseline.alphabetic,
          child: Text.rich(
            TextSpan(
              children: [
                if (link.kind == LinkKind.file)
                  WidgetSpan(
                    alignment: PlaceholderAlignment.middle,
                    child: Icon(
                      Icons.insert_drive_file_outlined,
                      size: 16,
                      color: color,
                    ),
                  ),
                TextSpan(text: target),
              ],
            ),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: style?.copyWith(
              height: 1.2,
              color: color,
              decoration: TextDecoration.underline,
              decorationColor: color,
            ),
          ),
        ),
      );
    }
    if (done < text.length) write(done, text.length);
    return TextSpan(style: style, children: parts);
  }
}

/// Whether what a link shows is read from the database.
bool _hasTarget(LinkSpan link) =>
    link.kind == LinkKind.block || link.kind == LinkKind.file;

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
  /// below that one. Without a block, in one at the end of the page. The
  /// cursor stays where it is. Gives the block the file is in.
  BlockRow addFile(String id, BlockRow? row, {bool own = false}) {
    final file = fileReference(id: id);
    BlockRow fill(BlockRow row, String text) {
      final selection = row.text.selection;
      write(row, text, text.length, Edit.shape);
      quiet = true;
      row.text.selection = selection;
      quiet = false;
      return row;
    }

    if (row == null || !rows.contains(row)) {
      if (rows.last.text.text.trim().isEmpty) return fill(rows.last, file);
      rows.add(newRow(newBlockId(), 0, ''));
      return fill(rows.last, file);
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

  /// The place an arrow key goes to if it leaves the block: the block above
  /// or below, or the box above or below. False if it stays in this one.
  bool cross(BlockRow row, LogicalKeyboardKey key) {
    final (back, sideways) = switch (key) {
      LogicalKeyboardKey.arrowUp => (true, false),
      LogicalKeyboardKey.arrowDown => (false, false),
      LogicalKeyboardKey.arrowLeft => (true, true),
      _ => (false, true),
    };
    final at = row.text.selection.extentOffset;
    final edge = back ? 0 : row.text.text.length;
    if (sideways ? at != edge : !atOuterLine(row, first: back)) return false;
    final all = docs.around(this);
    final next = all.indexWhere((one) => one.row == row) + (back ? -1 : 1);
    if (next < 0 || next >= all.length) return false;
    final to = all[next];
    // Up and down keep to one column, also through shorter lines.
    final x = sideways ? null : docs.column ??= columnOf(row);
    to.doc.focusRow(
      to.row,
      x == null
          ? (back ? to.row.text.text.length : 0)
          : placeAt(to.row, x, first: !back),
    );
    return true;
  }

  /// The start or the end of the cursor's row on screen.
  void toLineEdge(BlockRow row, {required bool end, required bool select}) {
    final to = lineEdge(row, end: end);
    if (to == null) return;
    row.text.selection = TextSelection(
      baseOffset: select ? row.text.selection.baseOffset : to.offset,
      extentOffset: to.offset,
      affinity: to.affinity,
    );
  }

  /// The cursor goes as far as the window is high. With `select` it stays in
  /// its block.
  void screenful(BlockRow row, {required bool down, required bool select}) {
    final x = docs.column ??= columnOf(row);
    final all = [
      for (final one in docs.around(this))
        if (!select || one.row == row) one,
    ];
    if (x == null) return;
    final to = screenAway(row, [for (final one in all) one.row], x, down: down);
    if (to == null) return;
    final one = all[to.index];
    if (one.row != row) return one.doc.focusRow(one.row, to.at);
    row.text.selection = TextSelection(
      baseOffset: select ? row.text.selection.baseOffset : to.at,
      extentOffset: to.at,
    );
    bringIntoView(row);
  }

  KeyEventResult onKey(BlockRow row, KeyEvent event) {
    final index = rows.indexOf(row);
    // A block that was just joined still gets the key's release. While an
    // input method is composing, the keys are its own.
    if (index < 0 || event is KeyUpEvent || row.text.value.composing.isValid) {
      return KeyEventResult.ignored;
    }
    final keys = HardwareKeyboard.instance;
    final shift = keys.isShiftPressed;
    final (cmd, ctrl) = (keys.isMetaPressed, keys.isControlPressed);
    final alt = keys.isAltPressed;
    final cursor = row.text.selection;
    if (suggestions.value case final open? when !cmd && !ctrl) {
      final some = open.length > 0;
      switch (event.logicalKey) {
        case LogicalKeyboardKey.arrowDown when some:
          choose(open.selected + 1);
          return KeyEventResult.handled;
        case LogicalKeyboardKey.arrowUp when some:
          choose(open.selected - 1);
          return KeyEventResult.handled;
        case LogicalKeyboardKey.enter ||
                LogicalKeyboardKey.numpadEnter ||
                LogicalKeyboardKey.tab
            when some && !shift && !alt:
          accept();
          return KeyEventResult.handled;
        case LogicalKeyboardKey.escape:
          suggestions.value = null;
          return KeyEventResult.handled;
      }
    }
    // These keep to one column. Any other key forgets it.
    final upDown = {
      LogicalKeyboardKey.arrowUp,
      LogicalKeyboardKey.arrowDown,
      LogicalKeyboardKey.pageUp,
      LogicalKeyboardKey.pageDown,
    };
    if (!upDown.contains(event.logicalKey)) docs.column = null;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowUp ||
              LogicalKeyboardKey.arrowDown ||
              LogicalKeyboardKey.arrowLeft ||
              LogicalKeyboardKey.arrowRight
          when !cmd &&
              !ctrl &&
              !shift &&
              !alt &&
              cursor.isValid &&
              cursor.isCollapsed &&
              cross(row, event.logicalKey):
        break;
      case LogicalKeyboardKey.keyZ when cmd && shift:
        redo();
      case LogicalKeyboardKey.keyZ when cmd || ctrl:
        undo();
      case LogicalKeyboardKey.keyR when ctrl:
        redo();
      case LogicalKeyboardKey.keyC when ctrl:
        copyHere(cutting: false);
      case LogicalKeyboardKey.keyX when ctrl:
        copyHere(cutting: true);
      case LogicalKeyboardKey.keyY when ctrl:
        pasteHere();
      case LogicalKeyboardKey.keyT when ctrl:
        nextTask(row);
      case LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter when cmd:
        nextTask(row);
      case LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter
          when shift || alt:
        breakLine(row);
      case LogicalKeyboardKey.keyJ when ctrl:
        breakLine(row);
      case LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter:
        enter(row);
      case LogicalKeyboardKey.keyK when ctrl:
        deleteToLineEnd(row);
      case LogicalKeyboardKey.home:
        toLineEdge(row, end: false, select: shift);
      case LogicalKeyboardKey.keyA when ctrl:
        toLineEdge(row, end: false, select: shift);
      case LogicalKeyboardKey.end:
        toLineEdge(row, end: true, select: shift);
      case LogicalKeyboardKey.keyE when ctrl:
        toLineEdge(row, end: true, select: shift);
      case LogicalKeyboardKey.pageUp:
        screenful(row, down: false, select: shift);
      case LogicalKeyboardKey.pageDown:
        screenful(row, down: true, select: shift);
      case LogicalKeyboardKey.keyB when ctrl:
        docs.zoom(row);
      case LogicalKeyboardKey.bracketRight when ctrl:
        docs.onLinks(row);
      case LogicalKeyboardKey.tab:
        move(index, deeper: !shift);
      case LogicalKeyboardKey.backspace
          when index > 0 && cursor.isCollapsed && cursor.start == 0:
        joinUp(index);
      case LogicalKeyboardKey.delete
          when index + 1 < rows.length &&
              cursor.isCollapsed &&
              cursor.start == row.text.text.length:
        joinUp(index + 1);
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }
}

/// A page: its own blocks, and the blocks elsewhere that link to it.
class PageDoc extends BlocksDoc {
  PageDoc(super.docs, this.name) {
    ready = load();
  }

  /// How many linked blocks are shown at first, and added by "more".
  static const linkedStep = 30;

  final String name;

  @override
  final steps = Steps();

  /// The blocks the cursor was in last, if they are as it left them.
  BlocksDoc? lastIn;

  @override
  String get source => name;

  /// Done when everything is read, or could not be.
  late final Future<void> ready;

  /// How many places on screen show it.
  int users = 0;

  List<LinkedDoc> linked = [];
  int linkedTotal = 0;
  int linkedLimit = linkedStep;

  /// The list of linked blocks changed.
  final linkedChanges = ValueNotifier(0);

  @override
  Future<List<PageBlock>?> read() => vault.loadPage(name: name);

  @override
  Future<bool> store(List<PageBlock> blocks) async {
    await vault.savePage(name: name, blocks: blocks);
    return true;
  }

  Future<void> load() => docs.inOrder(() async {
    try {
      final blocks = await vault.loadPage(name: name);
      await docs.know(blocks);
      if (disposed) return;
      start(blocks);
      await readLinked();
    } catch (problem) {
      if (!disposed) status.value = 'Database error: $problem';
    }
  });

  /// Reads which blocks link here. With `keep`, one that no longer does
  /// stays: it was just edited in front of you.
  Future<void> readLinked({bool keep = false}) async {
    final found = await vault.loadLinked(name: name, limit: linkedLimit);
    await docs.know(found.first.expand((one) => one.blocks));
    if (disposed) return;
    // A box can hold more blocks than the one it is for: those made in it.
    final old = {
      for (final doc in linked)
        for (final root in doc.roots) root.toInt(): doc,
    };
    // Each box once, also when two of its blocks link here.
    final next = {
      for (final one in found.first)
        old[one.roots.first.toInt()] ?? LinkedDoc(docs, one, steps),
    }.toList();
    for (final doc in linked.where((doc) => !next.contains(doc)).toList()) {
      if (keep || doc.dirty) {
        next.insert(linked.indexOf(doc).clamp(0, next.length), doc);
      } else {
        WidgetsBinding.instance.addPostFrameCallback((_) => doc.dispose());
      }
    }
    linkedTotal = found.total;
    if (listEquals(next, linked)) return;
    linked = next;
    linkedChanges.value++;
  }

  void drop(LinkedDoc doc) {
    linked = [
      for (final one in linked)
        if (one != doc) one,
    ];
    linkedChanges.value++;
    WidgetsBinding.instance.addPostFrameCallback((_) => doc.dispose());
  }

  /// Puts the cursor where it was left. On a first visit: in an empty block
  /// at the end of a journal, or in the first block of another page.
  void resume({required bool journal}) {
    if (!loaded) return;
    final last = lastIn;
    if (last != null && !last.disposed) {
      final was = last.now;
      final row = last.rows.where((row) => row.id == was.cursorId).firstOrNull;
      if (row != null) return last.focusRow(row, was.cursorAt);
    }
    journal ? writeAtEnd() : focusRow(rows.first, 0);
  }

  void moreLinked() {
    linkedLimit += linkedStep;
    docs.inOrder(() => readLinked(keep: true));
  }

  /// Saves the page and its linked blocks, as it is being left.
  Future<void> leave() async {
    for (final doc in linked.toList()) {
      await doc.save(leaving: true);
    }
    await save(leaving: true);
  }

  bool get unsaved => dirty || linked.any((doc) => doc.dirty);

  @override
  void dispose() {
    for (final doc in linked) {
      doc.dispose();
    }
    linkedChanges.dispose();
    super.dispose();
  }
}

/// A block on another page that links to the open one, or a block that is
/// opened alone. It is edited where it is stored: nothing is copied.
class LinkedDoc extends BlocksDoc {
  LinkedDoc(super.docs, LinkedBlocks found, this.steps)
    : source = found.source,
      above = found.above,
      _first = found.blocks.first.id,
      roots = found.roots {
    start(found.blocks);
  }

  final String _first;

  /// The block the box is for. Another one can be above it by now.
  String get block =>
      rows.any((row) => row.id == _first) ? _first : rows.first.id;

  @override
  final Steps steps;

  @override
  final String source;

  /// The blocks above it, which are only shown.
  List<Target> above;
  Int64List roots;

  /// Emptied, it is deleted from its page, but only when you leave.
  @override
  bool get waits => rows.every((row) => row.text.text.trim().isEmpty);

  @override
  Future<List<PageBlock>?> read() async {
    final found = await vault.reloadLinked(block: block);
    if (found == null || found.source != source) return null;
    above = found.above;
    roots = found.roots;
    return found.blocks;
  }

  @override
  Future<bool> store(List<PageBlock> blocks) async {
    final saved = await vault.saveLinked(roots: roots, blocks: blocks);
    if (saved != null && saved.isNotEmpty) roots = saved;
    return saved != null;
  }
}

/// Where files can be dropped: on a block, or beside the blocks of a page.
typedef DropPlace = ({BlocksDoc doc, BlockRow? row});

/// The pages kept in memory: those on screen, and a few used last.
class Docs {
  Docs(
    this.vault, {
    required this.onSaved,
    required this.onOpen,
    required this.onZoom,
    required this.onLinks,
    required this.onView,
    required this.tell,
  });

  /// How many pages that are not on screen are kept, with their undo.
  static const kept = 8;

  final Vault vault;
  final VoidCallback onSaved;

  /// Opens a page, with the cursor in a block of it if one is given.
  final void Function(String name, {String? block}) onOpen;

  /// Opens a block alone.
  final void Function(String block) onZoom;

  /// Shows the links of a block, to open one.
  final void Function(BlockRow row) onLinks;

  /// Shows a stored file.
  final void Function(String id, String name) onView;

  /// Shows a message for a moment.
  final void Function(String text) tell;

  late final pictures = Pictures(vault);

  /// The block that is open alone, if one is.
  LinkedDoc? view;

  /// The one asked for last is at the end.
  final open = <String, PageDoc>{};

  /// The recent pages, for a link that has no name yet.
  List<String> recent = const [];

  /// What the references on screen show, by the id of the block or file.
  final targets = ValueNotifier<Map<String, String>>(const {});

  /// The files being stored now, if any. Never fails.
  Future<void> adding = Future.value();

  /// Where files would land if they were let go now. See `drops.dart`.
  final over = ValueNotifier<DropPlace?>(null);

  /// Where up and down are heading, from the left of the window, while they
  /// go from block to block.
  double? column;

  /// What was copied or cut here. It never goes to the system's clipboard,
  /// which other programs can read.
  String? _copied;

  /// What the system's clipboard held then. If it holds something else now,
  /// that was copied later, in another program.
  String? _systemThen;

  Future<void> copy(String text) async {
    _copied = text;
    _systemThen = await _system();
  }

  Future<String?> get copied async {
    final system = await _system();
    return _copied != null && system == _systemThen ? _copied : system;
  }

  static Future<String?> _system() async =>
      (await Clipboard.getData(Clipboard.kTextPlain))?.text;

  Future<void> _last = Future.value();
  BlocksDoc? _current;

  /// Reading and saving, one after another: what is read is never older
  /// than what was saved before.
  Future<void> inOrder(Future<void> Function() work) =>
      _last = _last.then((_) => work()).catchError((Object _) {});

  /// The page, for a place on screen. Give it back with [release].
  PageDoc use(String name) {
    final old = open.remove(name);
    final doc = old ?? PageDoc(this, name);
    open[name] = doc;
    // Links to it may have been written since.
    if (old != null && doc.users == 0) inOrder(doc.readLinked);
    doc.users++;
    return doc;
  }

  void release(PageDoc doc) {
    doc.users--;
    if (doc.users == 0) doc.leave().then((_) => trim());
  }

  /// The cursor is in these blocks now. Those it left are saved at once.
  void nowIn(BlocksDoc doc) {
    final before = _current;
    _current = doc;
    pageOf(doc)?.lastIn = doc;
    if (before == null || before == doc || before.disposed) return;
    before.run = null;
    doc.run = null;
    before.save();
  }

  /// The page on screen that shows these blocks. Null for a block alone.
  PageDoc? pageOf(BlocksDoc doc) => open.values
      .where((page) => page == doc || page.linked.contains(doc))
      .firstOrNull;

  /// Every block of the page these are on, top to bottom, with its box.
  List<({BlocksDoc doc, BlockRow row})> around(BlocksDoc doc) {
    final page = pageOf(doc);
    return [
      for (final BlocksDoc box in page == null ? [doc] : [page, ...page.linked])
        for (final row in box.rows) (doc: box, row: row),
    ];
  }

  void zoom(BlockRow row) {
    if (row.text.text.trim().isEmpty) {
      return tell("An empty block can't be opened");
    }
    onZoom(row.id);
  }

  /// Blocks were saved: every other place that shows blocks of the same page
  /// reads them again, or it would save its old ones over them later.
  Future<void> changed(BlocksDoc saved) async {
    if (view case final view? when view != saved) {
      if (view.source == saved.source) await view.reload();
    }
    for (final page in open.values.toList()) {
      if (page != saved && page.source == saved.source) await page.reload();
      for (final doc in page.linked.toList()) {
        if (doc == saved || doc.source != saved.source) continue;
        if (!await doc.reload() && !doc.dirty) page.drop(doc);
      }
      final inside = page == saved || page.linked.contains(saved);
      if (page.users > 0 && page.loaded) await page.readLinked(keep: inside);
    }
    if (targets.value.isNotEmpty) await read(targets.value.keys.toList());
    onSaved();
  }

  /// Reads what the references in these blocks show.
  void want(BlocksDoc doc) =>
      _readNew(doc.rows.expand((row) => row.text.spans));

  /// The same before the blocks are on screen, so they don't change there.
  Future<void> know(Iterable<PageBlock> blocks) =>
      _readNew(blocks.expand((block) => LinkedText.linksIn(block.text)));

  Future<void> _readNew(Iterable<LinkSpan> links) async {
    final ids = {
      for (final link in links)
        if (_hasTarget(link)) link.target,
    }.difference(targets.value.keys.toSet());
    if (ids.isNotEmpty) await read(ids.toList());
  }

  /// One without a text is kept as empty: it is shown as it is written.
  Future<void> read(List<String> ids) async {
    final found = await vault.targets(ids: ids);
    targets.value = {
      ...targets.value,
      for (final id in ids) id: '',
      for (final target in found) target.id: target.text,
    };
  }

  /// Opens what a link points at.
  Future<void> follow(LinkSpan link) async {
    switch (link.kind) {
      case LinkKind.page:
        return onOpen(link.target);
      case LinkKind.file:
        final name = targets.value[link.target] ?? '';
        if (name.isEmpty) return tell('The file was deleted');
        return onView(link.target, name);
      case LinkKind.web:
        try {
          await openAddress(address: link.target);
        } catch (problem) {
          tell('$problem');
        }
        return;
      case LinkKind.block:
    }
    final page = await vault.pageOf(block: link.target);
    if (page == null) return tell('That no longer exists');
    onZoom(link.target);
  }

  /// Lets go of the oldest pages that are off screen.
  Future<void> trim() async {
    final idle = open.values.where((doc) => doc.users == 0).toList();
    for (final doc in idle.take(idle.length > kept ? idle.length - kept : 0)) {
      await doc.leave();
      // It may be on screen again. One that can't be saved is kept.
      if (doc.users > 0 || doc.unsaved || open[doc.name] != doc) continue;
      open.remove(doc.name);
      doc.dispose();
    }
  }

  /// Saves everything it can. False if something could not be saved: see
  /// [unsaved].
  Future<bool> close() async {
    await view?.save(leaving: true);
    for (final doc in open.values.toList()) {
      await doc.leave();
    }
    await _last;
    return unsaved.isEmpty;
  }

  /// The pages, linked boxes and the block alone with text that is not saved.
  List<BlocksDoc> get unsaved => [
    for (final BlocksDoc doc in [
      ?view,
      for (final page in open.values) ...[page, ...page.linked],
    ])
      if (doc.dirty) doc,
  ];
}
