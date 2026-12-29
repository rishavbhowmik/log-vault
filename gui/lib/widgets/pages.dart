// The list of every page that is not a journal, A→Z.
import 'package:flutter/material.dart';

import '../state/docs.dart';

class PageList extends StatefulWidget {
  const PageList({super.key, required this.docs});

  final Docs docs;

  @override
  State<PageList> createState() => _PageListState();
}

class _PageListState extends State<PageList> {
  static const rowHeight = 36.0;

  /// Names are read so many at a time, when their rows come on screen.
  static const step = 100;

  final scroll = ScrollController();
  final names = <int, List<String>>{};
  final asked = <int>{};
  int? total;
  String? problem;

  @override
  void initState() {
    super.initState();
    read();
  }

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  Future<void> read() async {
    try {
      // A page left without text is gone, and one just written is there.
      await widget.docs.close();
      final found = await widget.docs.vault.pageCount();
      if (mounted) setState(() => total = found);
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    }
  }

  Future<void> readStep(int number) async {
    if (!asked.add(number)) return;
    try {
      final found = await widget.docs.vault.pageNames(
        top: number * step,
        rows: step,
      );
      if (mounted) setState(() => names[number] = found);
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context).textTheme;
    final total = this.total;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 820),
        child: Material(
          type: MaterialType.transparency,
          child: CustomScrollView(
            controller: scroll,
            slivers: [
              SliverPadding(
                padding: const EdgeInsets.fromLTRB(32, 16, 32, 16),
                sliver: SliverToBoxAdapter(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Pages', style: theme.headlineSmall),
                      if (problem ??
                              (total == 0 ? 'Link to a page to make it.' : null)
                          case final note?)
                        Padding(
                          padding: const EdgeInsets.only(top: 16),
                          child: Text(note),
                        ),
                    ],
                  ),
                ),
              ),
              SliverPadding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 64),
                sliver: SliverFixedExtentList.builder(
                  itemExtent: rowHeight,
                  itemCount: total ?? 0,
                  itemBuilder: (context, index) => row(index),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget row(int index) {
    final here = names[index ~/ step];
    if (here == null) readStep(index ~/ step);
    final name = here?.elementAtOrNull(index % step);
    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: name == null ? null : () => widget.docs.onOpen(name),
      child: Container(
        alignment: Alignment.centerLeft,
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Text(name ?? '', maxLines: 1, overflow: TextOverflow.ellipsis),
      ),
    );
  }
}
