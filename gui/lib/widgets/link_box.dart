// The box that lists the links of a block, to open one with the keyboard.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../src/rust/api.dart';
import '../state/blocks_doc.dart';
import '../state/docs.dart';

/// Asks which link of a block to open, and opens it.
Future<void> askLink(BuildContext context, Docs docs, BlockRow row) async {
  final seen = <String>{};
  final all = row.text.spans.toList();
  final links = [
    for (final link in all)
      // Names of pages are the same in any case.
      if (seen.add(link.target.toLowerCase())) link,
  ];
  if (links.isEmpty) return docs.tell('No link in this block');
  final near = row.text.linkAt(row.text.selection.extentOffset);
  final target = near?.target.toLowerCase();
  final chosen = links.indexWhere((l) => l.target.toLowerCase() == target);
  final link = await showDialog<LinkSpan>(
    context: context,
    animationStyle: AnimationStyle.noAnimation,
    builder: (context) =>
        LinkBox(docs: docs, links: links, selected: chosen < 0 ? 0 : chosen),
  );
  if (link != null) await docs.follow(link);
}

class LinkBox extends StatefulWidget {
  const LinkBox({
    super.key,
    required this.docs,
    required this.links,
    required this.selected,
  });

  final Docs docs;
  final List<LinkSpan> links;
  final int selected;

  @override
  State<LinkBox> createState() => _LinkBoxState();
}

class _LinkBoxState extends State<LinkBox> {
  late int selected = widget.selected;

  LinkSpan get link => widget.links[selected];

  Future<void> copy() async {
    Navigator.pop(context);
    await copyWeb(widget.docs, link);
  }

  KeyEventResult onKey(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final last = widget.links.length - 1;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowDown:
        setState(() => selected = (selected + 1).clamp(0, last));
      case LogicalKeyboardKey.arrowUp:
        setState(() => selected = (selected - 1).clamp(0, last));
      case LogicalKeyboardKey.enter || LogicalKeyboardKey.numpadEnter:
        Navigator.pop(context, link);
      case LogicalKeyboardKey.escape:
        Navigator.pop(context);
      case LogicalKeyboardKey.keyC when link.kind == LinkKind.web:
        copy();
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return SimpleDialog(
      semanticLabel: 'Open a link',
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      // The rows stay clear of the round corners.
      contentPadding: const EdgeInsets.all(8),
      children: [
        Focus(
          autofocus: true,
          onKeyEvent: onKey,
          child: SizedBox(
            width: 480,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (index, link) in widget.links.indexed)
                  InkWell(
                    canRequestFocus: false,
                    borderRadius: BorderRadius.circular(6),
                    onTap: () => Navigator.pop(context, link),
                    child: Container(
                      decoration: BoxDecoration(
                        color: index == selected
                            ? colors.secondaryContainer
                            : null,
                        borderRadius: BorderRadius.circular(6),
                      ),
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          SizedBox(
                            width: 56,
                            child: Text(
                              link.kind.name,
                              style: TextStyle(color: colors.outline),
                            ),
                          ),
                          Expanded(
                            child: Text(
                              text(link),
                              maxLines: 3,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                if (link.kind == LinkKind.web)
                  Padding(
                    padding: const EdgeInsets.fromLTRB(12, 8, 12, 4),
                    child: Text(
                      'C copies the address',
                      style: TextStyle(color: colors.outline),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  String text(LinkSpan link) {
    final shown = widget.docs.targets.value[link.target];
    return shown == null || shown.isEmpty ? link.target : shown;
  }
}

/// Copies a web address to the system's clipboard: the only thing that may
/// go there.
Future<void> copyWeb(Docs docs, LinkSpan link) async {
  try {
    await copyAddress(address: link.target);
    docs.tell('Copied the address');
  } catch (problem) {
    docs.tell('$problem');
  }
}
