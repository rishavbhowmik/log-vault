// The way up in the title of a page, and the list of the pages under it.
import 'package:flutter/material.dart';

import '../src/rust/api.dart';
import '../state/docs.dart';
import '../state/page_doc.dart';

/// The name of a page. Each part above it opens that page.
class PageTitle extends StatelessWidget {
  const PageTitle({super.key, required this.name, required this.docs});

  final String name;
  final Docs docs;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final style = theme.textTheme.headlineSmall;
    final above = pagesAbove(name: name);
    // Without the name of the page it is under, and the slash.
    String part(String page, String? under) =>
        under == null ? page : page.substring(under.length + 1);
    return Wrap(
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        for (final (index, page) in above.indexed) ...[
          InkWell(
            onTap: () => docs.onOpen(page),
            child: Text(
              part(page, index == 0 ? null : above[index - 1]),
              style: style?.copyWith(color: theme.colorScheme.primary),
            ),
          ),
          Text(' / ', style: style),
        ],
        Text(part(name, above.lastOrNull), style: style),
        if (canRename(name: name))
          IconButton(
            tooltip: 'Rename',
            icon: const Icon(Icons.edit_outlined),
            iconSize: 16,
            color: theme.colorScheme.outline,
            visualDensity: VisualDensity.compact,
            onPressed: () => docs.onRename(name),
          ),
      ],
    );
  }
}

/// The pages under a page, as a tree.
class HierarchyList extends StatelessWidget {
  const HierarchyList({super.key, required this.doc});

  final PageDoc doc;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Padding(
        padding: const EdgeInsets.only(top: 40, bottom: 4),
        child: Text('Hierarchy', style: Theme.of(context).textTheme.labelLarge),
      ),
      for (final page in doc.under)
        Padding(
          padding: EdgeInsets.only(left: 24.0 * page.depth),
          child: InkWell(
            key: ValueKey('under ${page.name}'),
            onTap: () => doc.docs.onOpen(page.name),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: Text(
                page.name.split('/').last,
                style: TextStyle(color: Theme.of(context).colorScheme.primary),
              ),
            ),
          ),
        ),
    ],
  );
}
