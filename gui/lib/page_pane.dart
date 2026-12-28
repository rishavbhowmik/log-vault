// How a page looks: its title, and its blocks below each other.
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'block_menu.dart';
import 'page_doc.dart';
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
                  padding: const EdgeInsets.fromLTRB(32, 40, 32, 64),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              title,
                              style: Theme.of(context).textTheme.headlineSmall,
                            ),
                          ),
                          if (doc != null)
                            ValueListenableBuilder(
                              valueListenable: doc.status,
                              builder: (context, status, _) => Text(
                                status,
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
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
    );
  }
}

/// The blocks on other pages that link to this one, each in a box.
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
            if (doc.linked.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 40, bottom: 4),
                child: Text(
                  'Linked references',
                  style: Theme.of(context).textTheme.labelLarge,
                ),
              ),
            for (final one in doc.linked) box(context, one),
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

  Widget box(BuildContext context, LinkedDoc one) {
    final theme = Theme.of(context);
    final dim = TextStyle(
      fontSize: 14,
      height: 1.5,
      color: theme.colorScheme.onSurfaceVariant,
    );
    return GestureDetector(
      key: ObjectKey(one),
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
                  InkWell(
                    onTap: () =>
                        one.docs.onOpen(one.source, block: one.rows.first.id),
                    child: Text(
                      one.source,
                      style: TextStyle(color: theme.colorScheme.primary),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 4),
              for (final (depth, text) in one.above.indexed)
                Padding(
                  padding: EdgeInsets.only(left: 24.0 * depth + 24),
                  child: Text(
                    text,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: dim,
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
      onPointerDown: (down) =>
          BlockMenu.of(context).pressed = down.buttons == kSecondaryButton,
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
      child: Padding(
        // How a depth looks is only decided here.
        padding: EdgeInsets.fromLTRB(row.depth * 24.0, 3, 0, 3),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // As high as one line, so the dot is level with the first one.
            const SizedBox(
              width: 24,
              height: lineHeight,
              child: Center(child: CircleAvatar(radius: 2.5)),
            ),
            Expanded(
              child: CompositedTransformTarget(
                link: row.place,
                child: ValueListenableBuilder(
                  valueListenable: doc.docs.targets,
                  builder: (_, _, _) => field(row),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  static bool get _cmd => HardwareKeyboard.instance.isMetaPressed;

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
    // A click with Cmd opens the link it is on.
    onTapAlwaysCalled: true,
    onTap: () {
      if (!_cmd) return;
      final link = row.text.linkAt(row.text.selection.end);
      if (link != null) doc.docs.follow(link);
    },
    decoration: const InputDecoration.collapsed(hintText: null),
  );
}
