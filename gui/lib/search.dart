// Search over page names and the text of every block.
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'src/rust/api.dart';

/// Where to go: a page, or a block on it.
typedef Place = ({String page, String? block});

Future<Place?> showSearchBox(BuildContext context, Vault vault) =>
    showDialog<Place>(
      context: context,
      animationStyle: AnimationStyle.noAnimation,
      builder: (context) => SearchBox(vault: vault),
    );

class SearchBox extends StatefulWidget {
  const SearchBox({super.key, required this.vault});

  final Vault vault;

  @override
  State<SearchBox> createState() => _SearchBoxState();
}

class _SearchBoxState extends State<SearchBox> {
  static const pageStep = 3;
  static const textStep = 5;

  final input = TextEditingController();
  final chosen = GlobalKey();
  Found? found;
  String query = '';
  String? problem;
  int pages = pageStep;
  int texts = textStep;
  int selected = 0;
  int asked = 0;

  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  void typed(String text) {
    if (text.trim() == query) return;
    query = text.trim();
    pages = pageStep;
    texts = textStep;
    ask(select: 0);
  }

  Future<void> ask({required int select}) async {
    final mine = ++asked;
    try {
      final answer = query.isEmpty
          ? null
          : await widget.vault.search(query: query, pages: pages, texts: texts);
      // An answer to an older question is dropped.
      if (!mounted || mine != asked) return;
      setState(() {
        found = answer;
        problem = null;
        selected = select;
      });
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    }
  }

  /// What can be chosen, top to bottom, each with what it does.
  List<VoidCallback> get actions {
    final found = this.found;
    if (found == null) return const [];
    void go(String page, String? block) =>
        Navigator.pop(context, (page: page, block: block));
    return [
      for (final page in found.pages) () => go(page.name, null),
      if (found.morePages)
        () {
          pages += pageStep;
          // The first new result is where this row was.
          ask(select: found.pages.length);
        },
      for (final hit in found.texts) () => go(hit.page, hit.block),
      if (found.moreTexts)
        () {
          texts += textStep;
          ask(select: selected);
        },
    ];
  }

  KeyEventResult onKey(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent || input.value.composing.isValid) {
      return KeyEventResult.ignored;
    }
    final last = actions.length - 1;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowDown:
        select(math.min(selected + 1, last));
      case LogicalKeyboardKey.arrowUp:
        select(selected - 1);
      case LogicalKeyboardKey.enter:
        if (selected <= last) actions[selected]();
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  void select(int index) {
    setState(() => selected = math.max(0, index));
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final row = chosen.currentContext;
      if (row != null) Scrollable.ensureVisible(row, alignment: 0.5);
    });
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Dialog(
      // Hangs from a fixed place: results only make it longer.
      alignment: Alignment.topCenter,
      insetPadding: const EdgeInsets.fromLTRB(40, 96, 40, 40),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: SizedBox(
        width: 640,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Focus(
              onKeyEvent: onKey,
              child: TextField(
                controller: input,
                autofocus: true,
                autocorrect: false,
                enableSuggestions: false,
                contextMenuBuilder: null,
                onChanged: typed,
                decoration: const InputDecoration(
                  hintText: 'Search page names and text',
                  prefixIcon: Icon(Icons.search),
                  border: InputBorder.none,
                  contentPadding: EdgeInsets.symmetric(vertical: 18),
                ),
              ),
            ),
            if (problem case final problem?)
              Padding(padding: const EdgeInsets.all(16), child: Text(problem)),
            if (found case final found?) ...[
              const Divider(height: 1),
              Flexible(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: results(found, theme),
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  List<Widget> results(Found found, ThemeData theme) {
    final actions = this.actions;
    var index = 0;
    Widget row(Widget child) {
      final mine = index++;
      return InkWell(
        key: mine == selected ? chosen : null,
        onTap: actions[mine],
        child: Container(
          color: mine == selected ? theme.colorScheme.secondaryContainer : null,
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: child,
        ),
      );
    }

    final dim = TextStyle(color: theme.colorScheme.outline);
    Widget note(String text) => Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      child: Text(text, style: dim),
    );
    Widget heading(String text) => Padding(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
      child: Text(text, style: theme.textTheme.labelLarge),
    );
    final words = query.split(RegExp(r'\s+'));
    return [
      heading('Pages'),
      if (found.pages.isEmpty) note('No pages found'),
      for (final page in found.pages)
        row(
          Text.rich(
            TextSpan(
              text: page.name,
              children: [
                if (page.date case final date?)
                  TextSpan(text: '  $date', style: dim),
              ],
            ),
          ),
        ),
      if (found.morePages) row(Text('↓ more pages', style: dim)),
      heading('Text'),
      if (words.every((word) => word.runes.length < 3))
        note('Type 3 or more letters to search text')
      else if (found.texts.isEmpty)
        note('No text found'),
      for (final hit in found.texts)
        row(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(hit.page, style: dim),
              Text.rich(
                marked(hit, theme),
                maxLines: 3,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ),
        ),
      if (found.moreTexts) row(Text('↓ more text', style: dim)),
    ];
  }

  /// The block's text from a little before the first match, with the matches
  /// marked.
  TextSpan marked(TextFound hit, ThemeData theme) {
    final text = hit.text.replaceAll('\n', ' ').replaceAll('\t', ' ');
    var start = 0;
    if (hit.marks.isNotEmpty && hit.marks.first > 100) {
      final space = text.lastIndexOf(' ', hit.marks.first - 60);
      start = space < 0 ? 0 : space + 1;
    }
    final style = TextStyle(
      color: theme.colorScheme.primary,
      fontWeight: FontWeight.bold,
    );
    final parts = <TextSpan>[if (start > 0) const TextSpan(text: '… ')];
    var done = start;
    for (var i = 0; i + 1 < hit.marks.length; i += 2) {
      final (from, to) = (math.max(hit.marks[i], done), hit.marks[i + 1]);
      if (to <= from) continue;
      parts.add(TextSpan(text: text.substring(done, from)));
      parts.add(TextSpan(text: text.substring(from, to), style: style));
      done = to;
    }
    parts.add(TextSpan(text: text.substring(done)));
    return TextSpan(children: parts);
  }
}
