// The menu with the graphs, at the top right of the page.
import 'package:flutter/material.dart';

import '../src/rust/api.dart';

class GraphMenu extends StatefulWidget {
  const GraphMenu({
    super.key,
    required this.vault,
    required this.onOpen,
    required this.onNew,
    required this.onRename,
    required this.onImport,
    required this.onOptions,
  });

  final Vault vault;
  final void Function(int graph) onOpen;
  final VoidCallback onNew;

  /// Renames the open graph, which has this name now.
  final Future<void> Function(String name) onRename;
  final VoidCallback onImport;
  final VoidCallback onOptions;

  @override
  State<GraphMenu> createState() => _GraphMenuState();
}

class _GraphMenuState extends State<GraphMenu> {
  final menu = MenuController();
  List<Graph> graphs = const [];

  /// The open graph. Kept, as the menu is drawn once more after the vault of
  /// a graph is closed.
  late final int here = widget.vault.graph();

  String get name =>
      graphs.where((one) => one.id == here).firstOrNull?.name ?? '';

  @override
  void initState() {
    super.initState();
    read();
  }

  Future<void> read() async {
    final found = await widget.vault.graphs();
    if (mounted) setState(() => graphs = found);
  }

  @override
  Widget build(BuildContext context) => MenuAnchor(
    controller: menu,
    menuChildren: [
      for (final graph in graphs)
        MenuItemButton(
          key: ValueKey('graph ${graph.name}'),
          leadingIcon: Icon(graph.id == here ? Icons.check : null, size: 18),
          onPressed: graph.id == here
              ? menu.close
              : () => widget.onOpen(graph.id),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 320),
            child: Text(
              graph.name,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ),
      const Divider(height: 9),
      item('New graph…', widget.onNew),
      item('Rename this graph…', () async {
        await widget.onRename(name);
        await read();
      }),
      item('Import from Logseq…', widget.onImport),
      const Divider(height: 9),
      item('Options…', widget.onOptions),
    ],
    child: Tooltip(
      message: 'Graphs and options',
      child: TextButton(
        style: TextButton.styleFrom(
          minimumSize: const Size(0, 30),
          padding: const EdgeInsets.only(left: 10, right: 4),
          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        ),
        onPressed: () => menu.isOpen ? menu.close() : menu.open(),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 110),
              child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
            ),
            const Icon(Icons.arrow_drop_down, size: 18),
          ],
        ),
      ),
    ),
  );

  Widget item(String label, VoidCallback action) => MenuItemButton(
    leadingIcon: const SizedBox(width: 18),
    onPressed: action,
    child: Text(label),
  );
}
