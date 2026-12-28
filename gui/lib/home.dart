// The window: the journal or a page, and the recent pages on the right.
import 'dart:ui' show AppExitResponse;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'journal.dart';
import 'page_doc.dart';
import 'page_pane.dart';
import 'search.dart';
import 'src/rust/api.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.vault});

  final Vault vault;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  static const recentPages = 20;

  /// Today is the day the app started, as in the terminal app.
  final today = DateTime.now();
  final journal = GlobalKey<JournalState>();
  late final docs = Docs(widget.vault, onSaved: list, onOpen: goTo);
  late final AppLifecycleListener lifecycle;
  List<String> recent = [];

  bool searching = false;

  /// The open page. Null is the journal.
  String? page;

  @override
  void initState() {
    super.initState();
    lifecycle = AppLifecycleListener(onExitRequested: beforeQuit);
    list();
    // Ready to write, on today's journal.
    final doc = docs.use(dayName(today));
    doc.ready.then((_) => doc.writeAtEnd());
    HardwareKeyboard.instance.addHandler(onKey);
  }

  /// Cmd+F searches, wherever the cursor is.
  bool onKey(KeyEvent event) {
    if (event is! KeyDownEvent ||
        event.logicalKey != LogicalKeyboardKey.keyF ||
        !HardwareKeyboard.instance.isMetaPressed) {
      return false;
    }
    search();
    return true;
  }

  Future<void> search() async {
    if (searching) return;
    searching = true;
    final place = await showSearchBox(context, widget.vault);
    searching = false;
    if (place != null) await goTo(place.page, block: place.block);
  }

  /// Opens a page or a day, with the cursor in `block` if one is given.
  Future<void> goTo(String name, {String? block}) async {
    final stored = await widget.vault.storedName(name: name);
    if (!mounted) return;
    final doc = docs.use(stored);
    final day = dayOf(stored);
    if (day == null) {
      open(stored);
    } else {
      open(null);
      journal.currentState?.show(day, slowly: block == null);
    }
    await doc.ready;
    // After the frame that shows it.
    await WidgetsBinding.instance.endOfFrame;
    docs.release(doc);
    if (block == null) return;
    final row = doc.rows.where((row) => row.id == block).firstOrNull;
    if (row != null) doc.focusRow(row, row.text.text.length);
  }

  /// How many days ago a journal is. Null for a page, and for a day to come.
  int? dayOf(String name) {
    final date = DateTime.tryParse(name);
    if (date == null || dayName(date) != name) return null;
    final day = DateTime.utc(
      today.year,
      today.month,
      today.day,
    ).difference(DateTime.utc(date.year, date.month, date.day)).inDays;
    return day >= 0 && day < JournalState.days ? day : null;
  }

  @override
  void dispose() {
    lifecycle.dispose();
    HardwareKeyboard.instance.removeHandler(onKey);
    super.dispose();
  }

  Future<void> list() async {
    final names = await widget.vault.recentPages(limit: recentPages);
    docs.recent = names;
    if (mounted) setState(() => recent = names);
  }

  Future<AppExitResponse> beforeQuit() async {
    if (!await docs.close()) return AppExitResponse.cancel;
    widget.vault.dispose();
    return AppExitResponse.exit;
  }

  void open(String? name) {
    // Else the keys would still go to the page that is hidden now.
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => page = name);
  }

  void showToday() {
    open(null);
    journal.currentState?.show(0);
  }

  Widget row(String name, {required bool selected, VoidCallback? onTap}) =>
      ListTile(
        key: ValueKey(name),
        dense: true,
        visualDensity: VisualDensity.compact,
        selected: selected,
        title: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
        onTap: onTap,
      );

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context).textTheme;
    return Scaffold(
      body: Row(
        children: [
          Expanded(
            child: Stack(
              fit: StackFit.expand,
              children: [
                // Stays on its day while a page is open.
                Offstage(
                  offstage: page != null,
                  child: Journal(key: journal, docs: docs, today: today),
                ),
                if (page case final name?)
                  OpenPage(key: ValueKey(name), docs: docs, name: name),
              ],
            ),
          ),
          const VerticalDivider(width: 1),
          SizedBox(
            width: 220,
            child: Material(
              type: MaterialType.transparency,
              child: ListView(
                padding: const EdgeInsets.symmetric(vertical: 16),
                children: [
                  row('Search  ⌘F', selected: false, onTap: search),
                  row('Today', selected: false, onTap: showToday),
                  if (page != null)
                    row(
                      'Back to journal',
                      selected: false,
                      onTap: () => open(null),
                    ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
                    child: Text('Recent pages', style: theme.labelLarge),
                  ),
                  if (recent.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 16),
                      child: Text(
                        'Pages you write in or link to are listed here.',
                        style: theme.bodySmall,
                      ),
                    ),
                  for (final name in recent)
                    row(name, selected: name == page, onTap: () => open(name)),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// A page that is not a journal.
class OpenPage extends StatefulWidget {
  const OpenPage({super.key, required this.docs, required this.name});

  final Docs docs;
  final String name;

  @override
  State<OpenPage> createState() => _OpenPageState();
}

class _OpenPageState extends State<OpenPage> {
  final scroll = ScrollController();
  late final PageDoc doc = widget.docs.use(widget.name);

  @override
  void dispose() {
    widget.docs.release(doc);
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      PagePane(title: widget.name, doc: doc, scroll: scroll);
}
