// The menu a right click on a block opens.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../platform/keys.dart';
import '../src/rust/api.dart' show LinkKind, LinkSpan;
import '../state/blocks_doc.dart';
import 'link_box.dart';

class BlockMenu extends StatefulWidget {
  const BlockMenu({super.key, required this.doc, required this.child});

  final BlocksDoc doc;
  final Widget child;

  static BlockMenuState of(BuildContext context) =>
      context.findAncestorStateOfType<BlockMenuState>()!;

  @override
  State<BlockMenu> createState() => BlockMenuState();
}

class BlockMenuState extends State<BlockMenu> {
  final menu = MenuController();
  BlockRow? row;

  /// The right button is down.
  bool pressed = false;

  /// What was selected when the menu opened.
  var selection = const TextSelection.collapsed(offset: 0);

  @override
  void initState() {
    super.initState();
    HardwareKeyboard.instance.addHandler(onKey);
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(onKey);
    super.dispose();
  }

  /// Every key closes the menu. Esc does only that.
  bool onKey(KeyEvent event) {
    if (event is! KeyDownEvent || !menu.isOpen) return false;
    menu.close();
    return event.logicalKey == LogicalKeyboardKey.escape;
  }

  void open(BlockRow row, Offset at) {
    if (!mounted || !widget.doc.rows.contains(row)) return;
    final selected = row.text.selection;
    setState(() {
      this.row = row;
      selection = selected.isValid
          ? selected
          : TextSelection.collapsed(offset: row.text.text.length);
    });
    final box = context.findRenderObject()! as RenderBox;
    menu.open(position: box.globalToLocal(at));
  }

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      // Behind the text, not around it: a [MenuAnchor] takes the arrow keys
      // from what is inside it.
      Positioned.fill(
        child: MenuAnchor(
          controller: menu,
          menuChildren: [
            if (row case final row? when widget.doc.rows.contains(row))
              ...items(row),
          ],
          child: const SizedBox.expand(),
        ),
      ),
      widget.child,
    ],
  );

  List<Widget> items(BlockRow row) {
    final doc = widget.doc;
    final index = doc.rows.indexOf(row);
    final link = row.text.linkAt(selection.end);
    final some = !selection.isCollapsed;
    final children = doc.subtreeEnd(index) - index - 1;
    return [
      if (link != null) ...[
        item('Open link', () => doc.docs.follow(link)),
        if (link.kind == LinkKind.web)
          item('Copy address', () => copyWeb(doc.docs, link)),
        // Not for a task state, or a name that doesn't fit.
        if (link.kind != LinkKind.web &&
            doc.labelled(row, link, 'text') != null)
          item('Edit link text…', () => editLabel(row, link)),
        const Divider(height: 9),
      ],
      item(
        'Cut',
        some ? () => doc.cut(row, selection) : null,
        '${commandSign}X',
      ),
      item(
        'Copy',
        some ? () => doc.copy(row, selection) : null,
        '${commandSign}C',
      ),
      item('Paste', () => doc.paste(row, selection), '${commandSign}V'),
      const Divider(height: 9),
      item(
        'Copy block reference',
        row.text.text.trim().isEmpty ? null : () => doc.copyReference(row),
      ),
      item(
        'Open block alone',
        row.text.text.trim().isEmpty ? null : () => doc.docs.zoom(row),
        '⌃B',
      ),
      item('Next task state', () => doc.nextTask(row), '$commandSign↩'),
      const Divider(height: 9),
      item(
        'Indent',
        doc.moved(index, deeper: true) != null
            ? () => doc.move(index, deeper: true)
            : null,
        'Tab',
      ),
      item(
        'Outdent',
        doc.moved(index, deeper: false) != null
            ? () => doc.move(index, deeper: false)
            : null,
        '⇧Tab',
      ),
      const Divider(height: 9),
      item(switch (children) {
        0 => 'Delete block',
        1 => 'Delete block and 1 block under it',
        _ => 'Delete block and $children blocks under it',
      }, () => doc.delete(index)),
    ];
  }

  /// Asks for the text a link is shown as.
  Future<void> editLabel(BlockRow row, LinkSpan link) async {
    final doc = widget.doc;
    final text = row.text.text;
    final written = await showDialog<String>(
      context: context,
      builder: (context) => LinkTextDialog(
        text: link.label ?? '',
        write: (label) => doc.labelled(row, link, label),
      ),
    );
    // The block may have changed meanwhile, or be gone.
    if (written == null || doc.disposed || !doc.rows.contains(row)) return;
    if (row.text.text != text) return;
    doc.put(
      row,
      TextSelection(baseOffset: link.start, extentOffset: link.end),
      written,
    );
  }

  /// Without an action it is greyed out.
  Widget item(String label, VoidCallback? action, [String keys = '']) =>
      // Part of the field: a click here doesn't take the cursor away.
      TextFieldTapRegion(
        child: MenuItemButton(
          requestFocusOnHover: false,
          onPressed: action,
          trailingIcon: Text(keys),
          child: Text(label),
        ),
      );
}

class LinkTextDialog extends StatefulWidget {
  const LinkTextDialog({super.key, required this.text, required this.write});

  final String text;

  /// The link with this text. Null if it can't have it.
  final String? Function(String) write;

  @override
  State<LinkTextDialog> createState() => _LinkTextDialogState();
}

class _LinkTextDialogState extends State<LinkTextDialog> {
  late final input = TextEditingController(
    text: widget.text,
  )..selection = TextSelection(baseOffset: 0, extentOffset: widget.text.length);
  String? problem;

  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  void done() {
    final written = widget.write(input.text);
    if (written != null) return Navigator.pop(context, written);
    setState(() => problem = "The text can't have [ or ]");
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: const Text('Link text'),
    content: SizedBox(
      width: 380,
      child: TextField(
        controller: input,
        autofocus: true,
        autocorrect: false,
        enableSuggestions: false,
        contextMenuBuilder: null,
        onSubmitted: (_) => done(),
        decoration: InputDecoration(
          helperText: 'Empty: no text of its own',
          errorText: problem,
        ),
      ),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: const Text('Cancel'),
      ),
      FilledButton(onPressed: done, child: const Text('OK')),
    ],
  );
}
