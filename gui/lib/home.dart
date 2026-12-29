// The window: the journal or a page, and the recent pages on the right.
import 'dart:ui' show AppExitResponse;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'drops.dart';
import 'files.dart';
import 'journal.dart';
import 'link_box.dart';
import 'page_doc.dart';
import 'page_pane.dart';
import 'pages.dart';
import 'pictures.dart';
import 'search.dart';
import 'src/rust/api.dart';
import 'title_strip.dart';
import 'viewer.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.vault});

  final Vault vault;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  static const recentPages = 10;
  static const recentFiles = 5;

  /// Today is the day the app started, as in the terminal app.
  final today = DateTime.now();
  final journal = GlobalKey<JournalState>();
  late final Docs docs = Docs(
    widget.vault,
    onSaved: list,
    onOpen: goTo,
    onZoom: zoom,
    onLinks: (row) => askLink(context, docs, row),
    onView: view,
    tell: tell,
  );
  late final AppLifecycleListener lifecycle;
  List<String> recent = [];

  /// The files added last.
  List<StoredFile> added = [];
  List<TaskState> tasks = [];
  int listing = 0;

  bool searching = false;

  /// The open page. Null is the journal.
  String? page;

  /// The list that is open, if one is.
  Listing? all;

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

  /// The pages to go back to with Ctrl-O, the last one at the end.
  final trail = <String>[];

  /// The pages you came back from, for the way forward. The next is last.
  final ahead = <String>[];

  /// How many days ago the day on screen is.
  final day = ValueNotifier<int>(0);

  /// Counts what was opened: of two at once, the later one wins.
  int going = 0;

  void tell(String text) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(SnackBar(content: Text(text)));
  }

  /// Shows a stored file, if it is an image or a PDF.
  Future<void> view(String id, String name) async {
    if (!canShow(name)) return tell('Only images and PDFs can be shown');
    await showFile(context, widget.vault, id, name);
  }

  /// Cmd+F searches, and Ctrl-O goes back, wherever the cursor is.
  bool onKey(KeyEvent event) {
    // Not under a box or a file that is open.
    if (event is! KeyDownEvent || ModalRoute.of(context)?.isCurrent == false) {
      return false;
    }
    final keys = HardwareKeyboard.instance;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.keyF when keys.isMetaPressed:
        search();
      case LogicalKeyboardKey.keyO when keys.isControlPressed:
        back();
      default:
        return false;
    }
    return true;
  }

  Future<void> search() async {
    if (searching) return;
    searching = true;
    final place = await showSearchBox(context, docs);
    searching = false;
    if (place != null) await goTo(place.page, block: place.block, at: place.at);
  }

  /// The page that is open, or the day. Null for a list.
  String? get here => all != null ? null : page ?? journal.currentState?.name;

  /// Remembers the open page for Ctrl-O. From one block alone to the next,
  /// back still leads out of them.
  void remember() {
    if (docs.view == null && here != null) trail.add(here!);
    // A new way was taken: there is nothing ahead on it yet.
    ahead.clear();
  }

  void back() => step(trail, ahead);

  void forward() => step(ahead, trail);

  /// Opens the last page of `from` that is not the open one. The open one
  /// goes to `to`, to come back to it the other way.
  void step(List<String> from, List<String> to) {
    while (from.isNotEmpty) {
      final name = from.removeLast();
      if (docs.view == null && name == here) continue;
      if (docs.view == null && here != null) to.add(here!);
      goTo(name, keep: false);
      return;
    }
    // The buttons show what is left.
    setState(() {});
  }

  /// Saves the block that is open alone, and closes it. False if it could
  /// not be saved: it stays then.
  Future<bool> leaveView() async {
    final view = docs.view;
    if (view == null) return true;
    await view.save(leaving: true);
    if (view.dirty) {
      tell(view.status.value);
      return false;
    }
    if (docs.view != view || !mounted) return true;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => docs.view = null);
    WidgetsBinding.instance.addPostFrameCallback((_) => view.dispose());
    return true;
  }

  /// Opens a block alone.
  Future<void> zoom(String block) async {
    if (docs.view?.rows.first.id == block) {
      return tell('This block is already open');
    }
    final mine = ++going;
    // What is on screen is what opens.
    if (!await docs.close()) return tell("Couldn't save, so nothing opened");
    final found = await widget.vault.reloadLinked(block: block);
    if (found == null) return tell('That no longer exists');
    await docs.know(found.blocks);
    if (!mounted || mine != going) return;
    remember();
    if (!await leaveView() || !mounted || mine != going) return;
    final view = LinkedDoc(docs, found, Steps());
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      docs.view = view;
      all = null;
    });
    view.focusRow(view.rows.first, 0);
  }

  /// Opens a page or a day, with the cursor in `block` if one is given, or
  /// else where it was left. `keep` is to come back with Ctrl-O.
  Future<void> goTo(
    String name, {
    String? block,
    int? at,
    bool keep = true,
  }) async {
    final mine = ++going;
    final stored = await widget.vault.storedName(name: name);
    if (!mounted || mine != going) return;
    if (keep && (docs.view != null || stored != here)) remember();
    if (!await leaveView() || !mounted || mine != going) return;
    final doc = docs.use(stored);
    final day = dayOf(stored);
    final journalPage = dayName(DateTime.tryParse(stored) ?? today) == stored;
    void land() {
      if (!mounted || mine != going || doc.disposed) return;
      final row = doc.rows.where((row) => row.id == block).firstOrNull;
      if (row == null) return doc.resume(journal: journalPage);
      doc.focusRow(row, at ?? row.text.text.length);
    }

    open(day == null ? stored : null);
    await doc.ready;
    if (day != null && mine == going) {
      journal.currentState?.show(day, slowly: block == null, then: land);
    }
    // After the frame that shows it, the place on screen keeps it.
    await WidgetsBinding.instance.endOfFrame;
    if (day == null) land();
    docs.release(doc);
  }

  Future<void> openAll(Listing list) async {
    going++;
    if (all == list && docs.view == null) return;
    remember();
    if (await leaveView() && mounted) open(null, all: list);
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
    day.dispose();
    HardwareKeyboard.instance.removeHandler(onKey);
    super.dispose();
  }

  Future<void> list() async {
    final mine = ++listing;
    final names = await widget.vault.recentPages(limit: recentPages);
    final files = await widget.vault.files();
    final states = await widget.vault.tasks();
    if (!mounted || mine != listing) return;
    docs.recent = names;
    setState(() {
      recent = names;
      added = files.take(recentFiles).toList();
      tasks = states;
    });
  }

  bool quitting = false;

  Future<AppExitResponse> beforeQuit() async {
    // Asked again while the first one still saves, or waits for an answer.
    if (quitting) return AppExitResponse.cancel;
    quitting = true;
    // A file that is half stored would be lost.
    await docs.adding;
    if (!await docs.close() && !await quitUnsaved()) {
      quitting = false;
      return AppExitResponse.cancel;
    }
    await docs.pictures.stop();
    widget.vault.dispose();
    return AppExitResponse.exit;
  }

  /// Something could not be saved: asks whether to quit all the same.
  Future<bool> quitUnsaved() async {
    final unsaved = docs.unsaved;
    // Saved meanwhile, or nothing to ask in.
    if (unsaved.isEmpty) return true;
    if (!mounted) return false;
    final pages = {for (final doc in unsaved) doc.source}.join(', ');
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Quit without saving?'),
        content: SingleChildScrollView(
          child: Text(
            '${unsaved.first.status.value}\n\n'
            'Not saved: $pages. If you quit now, what you wrote there since '
            'the last save is lost.',
          ),
        ),
        actions: [
          TextButton(
            autofocus: true,
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Stay'),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Quit without saving'),
          ),
        ],
      ),
    );
    return sure ?? false;
  }

  void open(String? name, {Listing? all}) {
    // Else the keys would still go to the page that is hidden now.
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      page = name;
      this.all = all;
    });
  }

  Widget row(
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
  Widget heading(String text, [Listing? list]) => Padding(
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
              onPressed: () => openAll(list),
              child: const Text('All'),
            ),
        ],
      ),
    ),
  );

  /// Opens the search box. It looks like the field you then type in.
  Widget searchField() {
    final colors = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 8, 12, 8),
      child: Material(
        color: colors.surfaceContainerHigh,
        shape: const StadiumBorder(),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: search,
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
                Text('⌘F', style: TextStyle(color: colors.outline)),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget hint(String text) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 16),
    child: Text(text, style: Theme.of(context).textTheme.bodySmall),
  );

  @override
  Widget build(BuildContext context) {
    final view = docs.view;
    final onJournal = page == null && all == null && view == null;
    return Scaffold(
      body: DropArea(
        docs: docs,
        child: Row(
          children: [
            Expanded(
              child: Column(
                children: [
                  TitleStrip(
                    child: Stack(
                      alignment: Alignment.center,
                      children: [
                        Row(
                          children: [
                            const SizedBox(width: TitleStrip.buttons),
                            StripButton(
                              Icons.arrow_back,
                              'Back  ⌃O',
                              trail.isEmpty ? null : back,
                            ),
                            StripButton(
                              Icons.arrow_forward,
                              'Forward',
                              ahead.isEmpty ? null : forward,
                            ),
                            if (!onJournal)
                              StripButton(
                                Icons.menu_book,
                                'Back to journal',
                                () => goTo(journal.currentState!.name),
                              ),
                          ],
                        ),
                        // Over an older day: the way back up to today.
                        if (onJournal)
                          ValueListenableBuilder(
                            valueListenable: day,
                            builder: (context, day, _) => day == 0
                                ? const SizedBox.shrink()
                                : FilledButton.tonalIcon(
                                    style: FilledButton.styleFrom(
                                      minimumSize: const Size(0, 32),
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 14,
                                      ),
                                      tapTargetSize:
                                          MaterialTapTargetSize.shrinkWrap,
                                    ),
                                    onPressed: () => goTo(dayName(today)),
                                    icon: const Icon(
                                      Icons.arrow_upward,
                                      size: 16,
                                    ),
                                    label: const Text("Today's journal"),
                                  ),
                          ),
                      ],
                    ),
                  ),
                  Expanded(child: contents(view)),
                ],
              ),
            ),
            SizedBox(
              width: 240,
              child: Material(
                type: MaterialType.transparency,
                child: Column(
                  children: [
                    TitleStrip(child: searchField()),
                    Expanded(
                      child: ListView(
                        padding: const EdgeInsets.only(top: 8, bottom: 16),
                        children: [
                          heading('Tasks'),
                          for (final state in tasks)
                            row(
                              state.name,
                              key: ValueKey('task ${state.name}'),
                              count: '${state.blocks}',
                              selected: view == null && state.name == page,
                              onTap: () => goTo(state.name),
                            ),
                          const SizedBox(height: 16),
                          heading('Recent pages', Listing.pages),
                          if (recent.isEmpty)
                            hint(
                              'Pages you write in or link to are listed here.',
                            ),
                          for (final name in recent)
                            row(
                              name,
                              key: ValueKey('page $name'),
                              selected: view == null && name == page,
                              onTap: () => goTo(name),
                            ),
                          const SizedBox(height: 16),
                          heading('Recent files', Listing.files),
                          if (added.isEmpty)
                            hint('Drag a file from the Finder onto a block.'),
                          for (final file in added)
                            row(
                              file.name,
                              key: ValueKey('file ${file.id}'),
                              leading: FileIcon(
                                docs: docs,
                                id: file.id,
                                name: file.name,
                                size: 28,
                              ),
                              selected: false,
                              onTap: () => this.view(file.id, file.name),
                            ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget contents(LinkedDoc? view) => Stack(
    fit: StackFit.expand,
    children: [
      // Stays on its day while a page is open.
      Offstage(
        offstage: page != null || all != null || view != null,
        child: Journal(key: journal, docs: docs, today: today, day: day),
      ),
      if (page case final name?)
        Offstage(
          key: ValueKey(name),
          offstage: view != null,
          child: OpenPage(docs: docs, name: name),
        ),
      if (all case final list?)
        Offstage(
          key: ValueKey(list),
          offstage: view != null,
          child: switch (list) {
            Listing.pages => PageList(docs: docs),
            Listing.files => FileList(docs: docs),
          },
        ),
      if (view != null) BlockPane(key: ObjectKey(view), view: view),
    ],
  );
}

/// The lists that fill the place of a page.
enum Listing { pages, files }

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
