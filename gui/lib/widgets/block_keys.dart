// What the keys do in a block. The changes themselves are in `state/`.
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../platform/keys.dart';
import '../state/blocks_doc.dart';
import 'caret.dart';

extension BlockKeys on BlocksDoc {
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
    final (cmd, ctrl) = (commandPressed, keys.isControlPressed);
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
