// How a page looks: its title, and its blocks below each other.
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../platform/keys.dart';
import '../state/blocks_doc.dart';
import '../state/options.dart';
import '../state/page_doc.dart';
import 'block_keys.dart';
import 'block_menu.dart';
import 'drops.dart';
import 'hierarchy.dart';
import 'pictures.dart';
import 'suggest_box.dart';

/// Scrolls only when told to: [Journal] decides whether a gesture moves
/// within the day or on to the next one. The cursor still comes into view.
class HeldScrollPhysics extends ClampingScrollPhysics {
  const HeldScrollPhysics({super.parent});

  @override
  HeldScrollPhysics applyTo(ScrollPhysics? ancestor) =>
      HeldScrollPhysics(parent: buildParent(ancestor));

  @override
  bool shouldAcceptUserOffset(ScrollMetrics position) => false;
}

class PagePane extends StatelessWidget {
  const PagePane({
    super.key,
    required this.title,
    required this.doc,
    required this.scroll,
    this.physics,
  });

  /// Under the text, when the window is `view` high: so the last line can be
  /// scrolled up to the middle, and you needn't write at the edge.
  static double spaceBelow(double view) => view / 2;

  final String title;

  /// Null while the page is not needed yet: only its title is drawn.
  final PageDoc? doc;
  final ScrollController scroll;
  final ScrollPhysics? physics;

  @override
  Widget build(BuildContext context) {
    final doc = this.doc;
    return LayoutBuilder(
      builder: (context, room) => SingleChildScrollView(
        controller: scroll,
        physics: physics,
        child: DropTarget(
          doc: doc,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: doc?.writeAtEnd,
            child: ConstrainedBox(
              // Fills the window, also when there is little on the page.
              constraints: BoxConstraints(minHeight: room.maxHeight),
              child: Align(
                alignment: Alignment.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 820),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(
                      32,
                      16,
                      32,
                      spaceBelow(room.maxHeight),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: doc == null
                                  ? Text(
                                      title,
                                      style: Theme.of(
                                        context,
                                      ).textTheme.headlineSmall,
                                    )
                                  : PageTitle(name: title, docs: doc.docs),
                            ),
                            if (doc != null)
                              StatusText(
                                doc,
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                          ],
                        ),
                        const SizedBox(height: 16),
                        if (doc != null) Blocks(doc: doc),
                        if (doc != null) LinkedList(doc: doc),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The pages under this one, and the blocks on other pages that link to it,
/// each in a box.
class LinkedList extends StatelessWidget {
  const LinkedList({super.key, required this.doc});

  final PageDoc doc;

  @override
  Widget build(BuildContext context) {
    return ValueListenableBuilder(
      valueListenable: doc.linkedChanges,
      builder: (context, _, _) {
        final more = doc.linkedTotal - doc.linkedLimit;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (doc.under.isNotEmpty) HierarchyList(doc: doc),
            if (doc.linked.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 40, bottom: 4),
                child: Text(
                  'Linked references',
                  style: Theme.of(context).textTheme.labelLarge,
                ),
              ),
            for (final one in doc.linked)
              LinkedBox(key: ObjectKey(one), one: one),
            if (more > 0)
              TextButton(
                onPressed: doc.moreLinked,
                child: Text('↓ $more more'),
              ),
          ],
        );
      },
    );
  }
}

/// Whether it is saved, or why not. A long reason takes more rows.
class StatusText extends StatelessWidget {
  const StatusText(this.doc, {super.key, this.style});

  final BlocksDoc doc;
  final TextStyle? style;

  @override
  Widget build(BuildContext context) => ConstrainedBox(
    constraints: const BoxConstraints(maxWidth: 320),
    child: ValueListenableBuilder(
      valueListenable: doc.status,
      builder: (context, status, _) =>
          Text(status, textAlign: TextAlign.end, style: style),
    ),
  );
}

/// A block that is stored on another page, with the blocks above it dim.
class LinkedBox extends StatelessWidget {
  const LinkedBox({super.key, required this.one});

  final LinkedDoc one;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final dim = TextStyle(
      fontSize: 14,
      height: 1.5,
      color: theme.colorScheme.onSurfaceVariant,
    );
    return GestureDetector(
      // A click beside the text is not one on the page below.
      onTap: () {},
      child: Container(
        margin: const EdgeInsets.only(top: 12),
        padding: const EdgeInsets.fromLTRB(16, 8, 16, 12),
        decoration: BoxDecoration(
          border: Border.all(color: theme.colorScheme.outlineVariant),
          borderRadius: BorderRadius.circular(8),
        ),
        child: ListenableBuilder(
          listenable: one,
          builder: (context, _) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Align(
                      alignment: Alignment.centerLeft,
                      child: InkWell(
                        onTap: () =>
                            one.docs.onOpen(one.source, block: one.block),
                        child: Text(
                          one.source,
                          style: TextStyle(color: theme.colorScheme.primary),
                        ),
                      ),
                    ),
                  ),
                  Flexible(
                    child: StatusText(one, style: theme.textTheme.bodySmall),
                  ),
                ],
              ),
              const SizedBox(height: 4),
              for (final (depth, line) in one.above.indexed)
                Padding(
                  padding: EdgeInsets.only(left: 24.0 * depth + 24),
                  child: InkWell(
                    onTap: () => one.docs.onZoom(line.id),
                    child: Text(
                      line.text,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: dim,
                    ),
                  ),
                ),
              Padding(
                padding: EdgeInsets.only(left: 24.0 * one.above.length),
                child: Blocks(doc: one),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class Blocks extends StatelessWidget {
  const Blocks({super.key, required this.doc});

  static const textStyle = TextStyle(fontSize: 16, height: 1.5);
  static const lineHeight = 24.0;

  final BlocksDoc doc;

  @override
  Widget build(BuildContext context) {
    // The Edit menu's undo, too, is the page's and not the field's.
    return Actions(
      actions: {
        UndoTextIntent: CallbackAction<UndoTextIntent>(
          onInvoke: (_) => doc.undo(),
        ),
        RedoTextIntent: CallbackAction<RedoTextIntent>(
          onInvoke: (_) => doc.redo(),
        ),
        CopySelectionTextIntent: CallbackAction<CopySelectionTextIntent>(
          onInvoke: (copy) => doc.copyHere(cutting: copy.collapseSelection),
        ),
        PasteTextIntent: CallbackAction<PasteTextIntent>(
          onInvoke: (_) => doc.pasteHere(),
        ),
      },
      child: SuggestBox(
        doc: doc,
        child: BlockMenu(
          doc: doc,
          child: ListenableBuilder(
            listenable: doc,
            builder: (context, _) => Column(
              children: [for (final row in doc.rows) block(context, row)],
            ),
          ),
        ),
      ),
    );
  }

  Widget block(BuildContext context, BlockRow row) {
    row.focus.onKeyEvent = (_, event) => doc.onKey(row, event);
    return Listener(
      key: ValueKey(row.id),
      behavior: HitTestBehavior.opaque,
      onPointerDown: (down) {
        doc.docs.column = null;
        BlockMenu.of(context).pressed = down.buttons == kSecondaryButton;
      },
      onPointerUp: (up) {
        final menu = BlockMenu.of(context);
        if (!menu.pressed) return;
        menu.pressed = false;
        // After the field has selected the word under the click.
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => menu.open(row, up.position),
        );
        WidgetsBinding.instance.scheduleFrame();
      },
      child: DropTarget(
        doc: doc,
        row: row,
        child: Padding(
          // How a depth looks is only decided here.
          padding: EdgeInsets.fromLTRB(row.depth * 24.0, 3, 0, 3),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // As high as one line, so the dot is level with the first one.
              MouseRegion(
                cursor: SystemMouseCursors.click,
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () => doc.docs.zoom(row),
                  child: const SizedBox(
                    width: 24,
                    height: lineHeight,
                    child: Center(child: CircleAvatar(radius: 2.5)),
                  ),
                ),
              ),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    CompositedTransformTarget(
                      link: row.place,
                      child: ValueListenableBuilder(
                        valueListenable: doc.docs.targets,
                        builder: (_, _, _) => finished(row, field(row)),
                      ),
                    ),
                    BlockPictures(row: row, docs: doc.docs),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  /// A finished task is dim, but not while you write in it.
  Widget finished(BlockRow row, Widget field) => ListenableBuilder(
    listenable: Listenable.merge([row.text, row.focus]),
    builder: (context, field) => Opacity(
      opacity: !row.focus.hasFocus && row.done ? 0.5 : 1,
      child: field,
    ),
    child: field,
  );

  Widget field(BlockRow row) => TextField(
    controller: row.text,
    focusNode: row.focus,
    maxLines: null,
    style: textStyle,
    strutStyle: const StrutStyle(
      fontSize: 16,
      height: 1.5,
      forceStrutHeight: true,
    ),
    autocorrect: false,
    enableSuggestions: false,
    contextMenuBuilder: null,
    // A click with Cmd opens the link it is on. One without can ask to.
    onTapAlwaysCalled: true,
    onTap: () {
      final link = row.text.linkAt(row.text.selection.end);
      if (link == null) return;
      if (commandPressed) {
        doc.docs.follow(link);
      } else if (options.value.clickAsks && row.text.selection.isCollapsed) {
        doc.docs.onLinks(row);
      }
    },
    decoration: const InputDecoration.collapsed(hintText: null),
  );
}

/// A block opened alone: the same as a linked one, and nothing else.
class BlockPane extends StatelessWidget {
  const BlockPane({super.key, required this.view});

  final LinkedDoc view;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    child: Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 820),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(32, 4, 32, 64),
          child: LinkedBox(one: view),
        ),
      ),
    ),
  );
}
