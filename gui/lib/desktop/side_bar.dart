// The right side of the window: search, tasks, and what was used last.
import 'package:flutter/material.dart';

import '../platform/keys.dart';
import '../state/navigation.dart';
import '../state/options.dart';
import '../widgets/pictures.dart';
import 'title_strip.dart';

class SideBar extends StatelessWidget {
  const SideBar({super.key, required this.nav, required this.onSearch});

  final Navigation nav;
  final VoidCallback onSearch;

  Widget row(
    BuildContext context,
    String name, {
    required bool selected,
    required VoidCallback onTap,
    Key? key,
    Widget? leading,
    String? count,
  }) => InkWell(
    key: key,
    onTap: onTap,
    child: Container(
      height: 28,
      color: selected ? Theme.of(context).colorScheme.secondaryContainer : null,
      padding: const EdgeInsets.symmetric(horizontal: 16),
      child: Row(
        children: [
          if (leading != null) ...[leading, const SizedBox(width: 8)],
          Expanded(
            child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
          ),
          if (count != null)
            Text(
              count,
              style: TextStyle(color: Theme.of(context).colorScheme.outline),
            ),
        ],
      ),
    ),
  );

  /// The title of a part of the right bar. A click on *All* opens the list of
  /// all of them.
  Widget heading(BuildContext context, String text, [Listing? list]) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 0, 8, 0),
    child: SizedBox(
      height: 32,
      child: Row(
        children: [
          Expanded(
            child: Text(text, style: Theme.of(context).textTheme.labelLarge),
          ),
          if (list != null)
            TextButton(
              style: TextButton.styleFrom(
                minimumSize: const Size(40, 24),
                padding: const EdgeInsets.symmetric(horizontal: 8),
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
              ),
              onPressed: () => nav.openAll(list),
              child: const Text('All'),
            ),
        ],
      ),
    ),
  );

  /// Opens the search box. It looks like the field you then type in.
  Widget searchField(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 8, 12, 8),
      child: Material(
        color: colors.surfaceContainerHigh,
        shape: const StadiumBorder(),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onSearch,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Row(
              children: [
                Icon(Icons.search, size: 18, color: colors.onSurfaceVariant),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'Search',
                    style: TextStyle(color: colors.onSurfaceVariant),
                  ),
                ),
                Text(
                  '${commandSign}F',
                  style: TextStyle(color: colors.outline),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget hint(BuildContext context, String text) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 16),
    child: Text(text, style: Theme.of(context).textTheme.bodySmall),
  );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([nav, nav.lists, options]),
    builder: (context, _) => bar(context),
  );

  Widget bar(BuildContext context) {
    final lists = nav.lists;
    final view = nav.docs.view;
    return SizedBox(
      width: 240,
      child: Material(
        type: MaterialType.transparency,
        child: Column(
          children: [
            TitleStrip(child: searchField(context)),
            Expanded(
              child: ListView(
                padding: const EdgeInsets.only(top: 8, bottom: 16),
                children: [
                  if (options.value.tasks) ...[
                    heading(context, 'Tasks'),
                    for (final state in lists.tasks)
                      row(
                        context,
                        state.name,
                        key: ValueKey('task ${state.name}'),
                        count: '${state.blocks}',
                        selected: view == null && state.name == nav.page,
                        onTap: () => nav.goTo(state.name),
                      ),
                    const SizedBox(height: 16),
                  ],
                  heading(context, 'Recent pages', Listing.pages),
                  if (lists.recent.isEmpty)
                    hint(
                      context,
                      'Pages you write in or link to are listed here.',
                    ),
                  for (final name in lists.recent)
                    row(
                      context,
                      name,
                      key: ValueKey('page $name'),
                      selected: view == null && name == nav.page,
                      onTap: () => nav.goTo(name),
                    ),
                  const SizedBox(height: 16),
                  heading(context, 'Recent files', Listing.files),
                  if (lists.added.isEmpty)
                    hint(context, 'Drag a file from the Finder onto a block.'),
                  for (final file in lists.added)
                    row(
                      context,
                      file.name,
                      key: ValueKey('file ${file.id}'),
                      leading: FileIcon(
                        docs: nav.docs,
                        id: file.id,
                        name: file.name,
                        size: 28,
                      ),
                      selected: false,
                      onTap: () => nav.docs.onView(file.id, file.name),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
