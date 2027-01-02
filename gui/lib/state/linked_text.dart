// The text of a block, with its links: what they show, and that the cursor
// never stops inside one.
import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../src/rust/api.dart';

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
    if (!hasTarget(link)) return null;
    final target = targets.value[link.target];
    return target == null || target.isEmpty ? null : target;
  }

  /// Whether what a link points at was looked for and is not there.
  bool gone(LinkSpan link) =>
      hasTarget(link) && targets.value[link.target] == '';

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
        final color = hasTarget(link) ? colors.outline : colors.primary;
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
bool hasTarget(LinkSpan link) =>
    link.kind == LinkKind.block || link.kind == LinkKind.file;
