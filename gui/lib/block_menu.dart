// The menu a right click on a block opens.
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'page_doc.dart';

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
        const Divider(height: 9),
      ],
      item('Cut', some ? () => doc.cut(row, selection) : null, '⌘X'),
      item('Copy', some ? () => doc.copy(row, selection) : null, '⌘C'),
      item('Paste', () => doc.paste(row, selection), '⌘V'),
      const Divider(height: 9),
      item(
        'Copy block reference',
        row.text.text.trim().isEmpty ? null : () => doc.copyReference(row),
      ),
      item(
        'Indent',
        doc.canMove(index, 1) ? () => doc.move(index, 1) : null,
        'Tab',
      ),
      item(
        'Outdent',
        doc.canMove(index, -1) ? () => doc.move(index, -1) : null,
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
