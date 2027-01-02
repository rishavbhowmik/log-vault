// Where the cursor of a block is on screen, for the arrow keys.
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../state/blocks_doc.dart';

RenderEditable? _drawn(BlockRow row) => row.focus.context
    ?.findAncestorStateOfType<EditableTextState>()
    ?.renderEditable;

/// Whether the cursor is on the first, or the last, line of its block as it
/// is drawn. A long text has more lines than it has line breaks.
bool atOuterLine(BlockRow row, {required bool first}) {
  final drawn = _drawn(row);
  if (drawn == null) return false;
  final run = drawn.startVerticalCaretMovement(row.text.selection.extent);
  return !(first ? run.movePrevious() : run.moveNext());
}

/// How far the cursor is from the left of the window.
double? columnOf(BlockRow row) {
  final drawn = _drawn(row);
  if (drawn == null) return null;
  final caret = drawn.getLocalRectForCaret(row.text.selection.extent);
  return drawn.localToGlobal(caret.center).dx;
}

/// The place in the first, or the last, line of a block that is nearest to
/// `x` from the left of the window.
int placeAt(BlockRow row, double x, {required bool first}) {
  final drawn = _drawn(row);
  if (drawn == null) return first ? 0 : row.text.text.length;
  final end = TextPosition(offset: first ? 0 : row.text.text.length);
  final line = drawn.localToGlobal(drawn.getLocalRectForCaret(end).center);
  return drawn.getPositionForPoint(Offset(x, line.dy)).offset;
}

/// The start or the end of the row on screen the cursor is on.
TextPosition? lineEdge(BlockRow row, {required bool end}) {
  final line = _drawn(row)?.getLineAtOffset(row.text.selection.extent);
  if (line == null) return null;
  return end
      // The same place is the start of the next row: this one is meant.
      ? TextPosition(offset: line.end, affinity: TextAffinity.upstream)
      : TextPosition(offset: line.start);
}

/// The place a window's height above or below the cursor, at `x` from the
/// left of the window: in which of `rows`, and where in its text.
({int index, int at})? screenAway(
  BlockRow row,
  List<BlockRow> rows,
  double x, {
  required bool down,
}) {
  final (drawn, context) = (_drawn(row), row.focus.context);
  if (drawn == null || context == null) return null;
  final caret = drawn.getLocalRectForCaret(row.text.selection.extent);
  final height = Scrollable.maybeOf(
    context,
    axis: Axis.vertical,
  )?.position.viewportDimension;
  final far = height ?? MediaQuery.sizeOf(context).height;
  final y = drawn.localToGlobal(caret.center).dy + (down ? far : -far);
  ({int index, int at})? best;
  var least = double.infinity;
  for (final (index, one) in rows.indexed) {
    final drawn = _drawn(one);
    if (drawn == null) continue;
    final top = drawn.localToGlobal(Offset.zero).dy;
    final near = y.clamp(top + 1, top + drawn.size.height - 1);
    if ((near - y).abs() >= least) continue;
    least = (near - y).abs();
    best = (
      index: index,
      at: drawn.getPositionForPoint(Offset(x, near)).offset,
    );
  }
  return best;
}

/// Scrolls to the cursor. A field does this itself only when it is typed in.
void bringIntoView(BlockRow row) => row.focus.context
    ?.findAncestorStateOfType<EditableTextState>()
    ?.bringIntoView(row.text.selection.extent);
