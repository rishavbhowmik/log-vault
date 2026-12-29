// The small list under the cursor while a link is typed.
import 'package:flutter/material.dart';

import '../src/rust/api.dart' show LinkKind;
import '../state/blocks_doc.dart';
import 'files.dart';
import 'pictures.dart';

class SuggestBox extends StatefulWidget {
  const SuggestBox({super.key, required this.doc, required this.child});

  final BlocksDoc doc;
  final Widget child;

  @override
  State<SuggestBox> createState() => _SuggestBoxState();
}

class _SuggestBoxState extends State<SuggestBox> {
  static const rowHeight = 32.0;
  static const width = 380.0;

  final portal = OverlayPortalController();

  @override
  void initState() {
    super.initState();
    portal.show();
  }

  @override
  Widget build(BuildContext context) => OverlayPortal(
    controller: portal,
    overlayChildBuilder: (context) => ValueListenableBuilder(
      valueListenable: widget.doc.suggestions,
      builder: (context, open, _) =>
          open == null ? const SizedBox() : list(context, open),
    ),
    child: widget.child,
  );

  Widget list(BuildContext context, Suggestions open) {
    final hint = open.typing.kind == LinkKind.block && open.onlyHot;
    final rows = open.length + (hint ? 1 : 0);
    final field = open.row.focus.context
        ?.findAncestorStateOfType<EditableTextState>();
    if (rows == 0 || field == null) return const SizedBox();
    // Under the start of the link, or above it without room below.
    final render = field.renderEditable;
    final caret = render.getLocalRectForCaret(
      TextPosition(offset: open.typing.start),
    );
    final window = MediaQuery.sizeOf(context);
    final at = render.localToGlobal(caret.topLeft);
    final height = rows * rowHeight + 10;
    final below = at.dy + caret.height + height + 8 < window.height;
    final left = at.dx.clamp(8.0, window.width - width - 8) - at.dx;
    return Positioned(
      left: 0,
      top: 0,
      width: width,
      height: height,
      child: CompositedTransformFollower(
        link: open.row.place,
        showWhenUnlinked: false,
        offset: Offset(
          caret.left + left,
          below ? caret.bottom + 4 : caret.top - height - 4,
        ),
        // Part of the field: a click here doesn't take the cursor away.
        child: TextFieldTapRegion(
          child: Material(
            elevation: 8,
            borderRadius: BorderRadius.circular(8),
            clipBehavior: Clip.antiAlias,
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: Column(
                children: [
                  for (var i = 0; i < open.length; i++) row(context, open, i),
                  if (hint)
                    note(context, 'Type 3 letters to search all blocks'),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget row(BuildContext context, Suggestions open, int index) {
    // A block with its page, a file with its day.
    final block = index - open.pages.length;
    final (text, dim) = switch (open.typing.kind) {
      LinkKind.block when block < 0 => (open.pages[index], 'page'),
      LinkKind.block => (
        open.blocks[block].text.trim().split('\n').first,
        open.blocks[block].page,
      ),
      LinkKind.file => (open.files[index].name, dayAdded(open.files[index])),
      LinkKind.page when index < open.pages.length => (open.pages[index], ''),
      LinkKind.page || LinkKind.web => ('+ New page', ''),
    };
    final colors = Theme.of(context).colorScheme;
    return InkWell(
      onTap: () {
        widget.doc.choose(index);
        widget.doc.accept();
      },
      child: Container(
        height: rowHeight,
        padding: const EdgeInsets.symmetric(horizontal: 12),
        color: index == open.selected ? colors.secondaryContainer : null,
        child: Row(
          children: [
            if (open.typing.kind == LinkKind.file)
              Padding(
                padding: const EdgeInsets.only(right: 8),
                child: FileIcon(
                  docs: widget.doc.docs,
                  id: open.files[index].id,
                  name: open.files[index].name,
                  size: rowHeight,
                ),
              ),
            Expanded(
              child: Text(text, maxLines: 1, overflow: TextOverflow.ellipsis),
            ),
            if (dim.isNotEmpty)
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 130),
                child: Padding(
                  padding: const EdgeInsets.only(left: 12),
                  child: Text(
                    dim,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(color: colors.outline),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  Widget note(BuildContext context, String text) => Container(
    height: rowHeight,
    alignment: Alignment.centerLeft,
    padding: const EdgeInsets.symmetric(horizontal: 12),
    child: Text(
      text,
      style: TextStyle(color: Theme.of(context).colorScheme.outline),
    ),
  );
}
