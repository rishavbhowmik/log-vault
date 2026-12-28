// Open pages: their blocks, undo and saving. Nothing here knows how they look.
import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;

import 'src/rust/api.dart';

/// A text field's text. Links have another colour, and a reference to a block
/// is shown as the first line of that block.
///
/// Such a reference looks the same whether the block is written in or not, so
/// no line moves when the cursor comes. For the cursor it is one character.
class LinkedText extends TextEditingController {
  LinkedText(this.targets, {super.text});

  /// What the references show, by the id of the block. See [Docs.targets].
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
      text.contains(RegExp(r'\[\[|#|\(\(')) ? links(text: text) : const [];

  /// The link the character at `at` is part of, or that ends there.
  LinkSpan? linkAt(int at) =>
      spans.where((link) => link.start <= at && at <= link.end).firstOrNull;

  /// What a link shows in place of its text. Null if it is shown as written.
  String? shown(LinkSpan link) {
    final target = link.toBlock ? targets.value[link.target] : null;
    return target == null || target.isEmpty ? null : target;
  }

  @override
  set value(TextEditingValue next) => super.value = _whole(next);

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
        final color = link.toBlock ? colors.outline : colors.primary;
        write(link.start, link.end, TextStyle(color: color));
        continue;
      }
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
          child: Text(
            target,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: style?.copyWith(
              height: 1.2,
              color: colors.primary,
              decoration: TextDecoration.underline,
              decorationColor: colors.primary,
            ),
          ),
        ),
      );
    }
    if (done < text.length) write(done, text.length);
    return TextSpan(style: style, children: parts);
  }
}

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
  bool onlyHot = false;
  int selected = 0;

  /// For pages the last one is `+ New page`.
  int get length => typing.block ? blocks.length : pages.length + 1;
}

/// The page at one moment, and where the cursor was: one step of undo.
class Moment {
  Moment(this.blocks, this.cursorId, this.cursorAt);

  final List<({String id, int depth, String text})> blocks;
  final String? cursorId;
  final int cursorAt;
}

enum Edit { typing, deleting, shape }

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
  Future<bool> write(List<PageBlock> blocks);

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

  /// Undo is for the whole page. `now` is the page after the last change.
  final undoSteps = <Moment>[];
  final redoSteps = <Moment>[];
  Moment now = Moment(const [], null, 0);

  /// What is being done, if the next change still belongs to the same step.
  Edit? run;

  /// The page itself changes texts and cursors: no step of undo.
  bool quiet = false;

  @override
  void dispose() {
    disposed = true;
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
    if (listEquals(blocks, now.blocks)) return true;
    // Its steps would bring back what was changed elsewhere.
    undoSteps.clear();
    redoSteps.clear();
    run = null;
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
    final row = newRow(newBlockId(), 0, '');
    rows.add(row);
    focusRow(row, 0);
    edited(Edit.shape, row, 0);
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

  /// A field's text or cursor changed.
  void heard(BlockRow row) {
    if (quiet) return;
    final text = row.text.text;
    final at = row.text.selection.end;
    if (text != row.seen) {
      final kind = text.length < row.seen.length ? Edit.deleting : Edit.typing;
      row.seen = text;
      edited(kind, row, at < 0 ? text.length : at);
      suggest(row, at);
    } else if (at >= 0 && (now.cursorId != row.id || now.cursorAt != at)) {
      // The cursor moved: what is typed next is a new step.
      run = null;
      now = Moment(now.blocks, row.id, at);
      suggestions.value = null;
    }
  }

  /// Notes a change that was just made, with the cursor after it. Changes of
  /// one kind in a row, without a pause, are one step.
  void edited(Edit kind, BlockRow cursor, int at) {
    if (kind == Edit.shape || kind != run) undoSteps.add(now);
    redoSteps.clear();
    run = kind == Edit.shape ? null : kind;
    now = moment(cursor, at);
    changed();
    // Typing changes no row but its own, and that one draws itself.
    if (kind == Edit.shape) {
      suggestions.value = null;
      notifyListeners();
    }
  }

  void step(List<Moment> from, List<Moment> to) {
    if (from.isEmpty) return;
    to.add(now);
    final back = now = from.removeLast();
    run = null;
    suggestions.value = null;
    place(back.blocks);
    final cursor = rows.where((row) => row.id == back.cursorId).firstOrNull;
    if (cursor != null) focusRow(cursor, back.cursorAt);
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

  void undo() => step(undoSteps, redoSteps);
  void redo() => step(redoSteps, undoSteps);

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
    final blocks = [
      for (final row in rows)
        PageBlock(id: row.id, depth: row.depth, text: row.text.text),
    ];
    try {
      final kept = await write(blocks);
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
    if (old != null && old.typing.block == found.block) {
      next
        ..pages = old.pages
        ..blocks = old.blocks
        ..onlyHot = old.onlyHot;
    }
    if (!found.block && found.query.isEmpty) {
      next.pages = docs.recent.take(6).toList();
      suggestions.value = next;
      return;
    }
    suggestions.value = next;
    try {
      final answer = Suggestions(row, found);
      if (found.block) {
        final offers = await vault.suggestBlocks(
          query: found.query,
          inside: row.id,
        );
        answer
          ..blocks = offers.blocks
          ..onlyHot = offers.onlyHot;
      } else {
        answer.pages = await vault.suggestPages(query: found.query);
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
    final block = open.typing.block ? open.blocks[open.selected] : null;
    final done = complete(
      text: row.text.text,
      at: row.text.selection.end,
      page: !open.typing.block && open.selected < open.pages.length
          ? open.pages[open.selected]
          : null,
      block: block?.block,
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
    quiet = true;
    row.text.value = TextEditingValue(
      text: done.text,
      selection: TextSelection.collapsed(offset: done.cursor),
    );
    row.seen = done.text;
    quiet = false;
    edited(Edit.shape, row, done.cursor);
    docs.want(this);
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
    // Undo comes back to here.
    now = Moment(now.blocks, row.id, row.text.selection.end);
  }

  /// The row after `index` and all its children.
  int subtreeEnd(int index) {
    var end = index + 1;
    while (end < rows.length && rows[end].depth > rows[index].depth) {
      end++;
    }
    return end;
  }

  bool canMove(int index, int by) => by > 0
      ? index > 0 && rows[index].depth <= rows[index - 1].depth
      : rows[index].depth > 0;

  void move(int index, int by) {
    if (!canMove(index, by)) return;
    final row = rows[index];
    for (var i = index, end = subtreeEnd(index); i < end; i++) {
      rows[i].depth += by;
    }
    edited(Edit.shape, row, row.text.selection.end);
  }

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

  void copyReference(BlockRow row) => docs.copy(blockReference(id: row.id));

  void cut(BlockRow row, TextSelection selected) {
    copy(row, selected);
    put(row, selected, '');
  }

  Future<void> paste(BlockRow row, TextSelection selected) async {
    final text = await docs.copied;
    if (text == null || disposed || !rows.contains(row)) return;
    put(row, selected, text.replaceAll(RegExp(r'\r\n?'), '\n'));
  }

  /// Writes over what is selected: one step of undo.
  void put(BlockRow row, TextSelection selected, String text) {
    final old = row.text.text;
    if (selected.end > old.length) return;
    final at = selected.start + text.length;
    run = null;
    row.text.value = TextEditingValue(
      text: selected.textBefore(old) + text + selected.textAfter(old),
      selection: TextSelection.collapsed(offset: at),
    );
    run = null;
    suggestions.value = null;
    asked++;
    docs.want(this);
    focusRow(row, at);
  }

  /// The keys and the Edit menu: the block with the cursor. With nothing
  /// selected, a copy is a reference to the block.
  void copyHere({required bool cutting}) {
    final row = rows.where((row) => row.focus.hasFocus).firstOrNull;
    if (row == null) return;
    final selected = row.text.selection;
    if (selected.isValid && !selected.isCollapsed) {
      cutting ? cut(row, selected) : copy(row, selected);
    } else if (!cutting && row.text.text.trim().isNotEmpty) {
      copyReference(row);
    }
  }

  void pasteHere() {
    final row = rows.where((row) => row.focus.hasFocus).firstOrNull;
    if (row != null && row.text.selection.isValid) {
      paste(row, row.text.selection);
    }
  }

  void openBelow(int index) {
    final depth = rows[index].depth;
    final child = index + 1 < rows.length && rows[index + 1].depth > depth;
    final row = newRow(newBlockId(), depth + (child ? 1 : 0), '');
    rows.insert(index + 1, row);
    focusRow(row, 0);
    edited(Edit.shape, row, 0);
  }

  void joinUp(int index) {
    final row = rows[index];
    final above = rows[index - 1];
    final meet = above.text.text.length;
    quiet = true;
    above.text.text += row.text.text;
    above.seen = above.text.text;
    quiet = false;
    rows.removeAt(index);
    // Its field is still on screen until the next frame.
    afterFrame(row.dispose);
    focusRow(above, meet);
    edited(Edit.shape, above, meet);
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
        case LogicalKeyboardKey.enter || LogicalKeyboardKey.tab
            when some && !shift:
          accept();
          return KeyEventResult.handled;
        case LogicalKeyboardKey.escape:
          suggestions.value = null;
          return KeyEventResult.handled;
      }
    }
    switch (event.logicalKey) {
      case LogicalKeyboardKey.keyZ when cmd && shift:
        redo();
      case LogicalKeyboardKey.keyZ when cmd || ctrl:
        undo();
      case LogicalKeyboardKey.keyR when ctrl:
        redo();
      case LogicalKeyboardKey.enter when !shift:
        openBelow(index);
      case LogicalKeyboardKey.tab:
        move(index, shift ? -1 : 1);
      case LogicalKeyboardKey.backspace
          when index > 0 &&
              cursor.isCollapsed &&
              cursor.start == 0 &&
              // Joining a block that has children is not in this trial.
              subtreeEnd(index) == index + 1:
        joinUp(index);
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
  Future<bool> write(List<PageBlock> blocks) async {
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
    final old = {for (final doc in linked) doc.roots.first.toInt(): doc};
    final next = [
      for (final one in found.first)
        old.remove(one.roots.first.toInt()) ?? LinkedDoc(docs, one),
    ];
    for (final doc in old.values) {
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

/// A block on another page that links to the open one. It is edited where it
/// is stored: nothing is copied.
class LinkedDoc extends BlocksDoc {
  LinkedDoc(super.docs, LinkedBlocks found)
    : source = found.source,
      above = found.above,
      roots = found.roots {
    start(found.blocks);
  }

  @override
  final String source;
  List<String> above;
  Int64List roots;

  /// Emptied, it is deleted from its page, but only when you leave.
  @override
  bool get waits => rows.every((row) => row.text.text.trim().isEmpty);

  @override
  Future<List<PageBlock>?> read() async {
    final found = await vault.reloadLinked(block: rows.first.id);
    if (found == null || found.source != source) return null;
    above = found.above;
    roots = found.roots;
    return found.blocks;
  }

  @override
  Future<bool> write(List<PageBlock> blocks) async {
    final saved = await vault.saveLinked(roots: roots, blocks: blocks);
    if (saved != null && saved.isNotEmpty) roots = saved;
    return saved != null;
  }
}

/// The pages kept in memory: those on screen, and a few used last.
class Docs {
  Docs(this.vault, {required this.onSaved, required this.onOpen});

  /// How many pages that are not on screen are kept, with their undo.
  static const kept = 8;

  final Vault vault;
  final VoidCallback onSaved;

  /// Opens a page, with the cursor in a block of it if one is given.
  final void Function(String name, {String? block}) onOpen;

  /// The one asked for last is at the end.
  final open = <String, PageDoc>{};

  /// The recent pages, for a link that has no name yet.
  List<String> recent = const [];

  /// What the block references on screen show, by the id of the block.
  final targets = ValueNotifier<Map<String, String>>(const {});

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
    if (before != null && before != doc && !before.disposed) before.save();
  }

  /// Blocks were saved: every other place that shows blocks of the same page
  /// reads them again, or it would save its old ones over them later.
  Future<void> changed(BlocksDoc saved) async {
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
        if (link.toBlock) link.target,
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
    if (!link.toBlock) return onOpen(link.target);
    final page = await vault.pageOf(block: link.target);
    if (page != null) onOpen(page, block: link.target);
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

  /// Saves everything. False if something could not be saved.
  Future<bool> close() async {
    for (final doc in open.values.toList()) {
      await doc.leave();
      if (doc.unsaved) return false;
    }
    await _last;
    return true;
  }
}
