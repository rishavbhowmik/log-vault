// The window of the desktop app: what is open, and the bar on the right.
import 'dart:ui' show AppExitResponse;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../platform/keys.dart';
import '../platform/screenshots.dart';
import '../platform/window.dart';
import '../src/rust/api.dart';
import '../state/days.dart';
import '../state/navigation.dart';
import '../state/pictures.dart';
import '../state/screenshots.dart';
import '../widgets/contents.dart';
import '../widgets/drops.dart';
import '../widgets/journal.dart';
import '../widgets/link_box.dart';
import '../widgets/name_box.dart';
import '../widgets/options_box.dart';
import '../widgets/search.dart';
import '../widgets/viewer.dart';
import 'graph_menu.dart';
import 'side_bar.dart';
import 'title_strip.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({
    super.key,
    required this.vault,
    required this.onGraph,
    this.notice,
  });

  final Vault vault;

  /// Another graph was opened. The vault from before is closed.
  final void Function(Vault vault, String? notice) onGraph;

  /// Said when it is on screen.
  final String? notice;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  final journal = GlobalKey<JournalState>();
  late final Navigation nav = Navigation(
    widget.vault,
    journal: () => journal.currentState,
    onLinks: (row) => askLink(context, nav.docs, row),
    onView: view,
    onRename: renamePage,
    tell: tell,
  );
  late final AppLifecycleListener lifecycle;
  bool searching = false;

  @override
  void initState() {
    super.initState();
    lifecycle = AppLifecycleListener(onExitRequested: beforeQuit);
    nav.lists.read();
    // Ready to write, on today's journal.
    final doc = nav.docs.use(dayName(nav.today));
    doc.ready.then((_) => doc.writeAtEnd());
    HardwareKeyboard.instance.addHandler(onKey);
    takeScreenshots();
    if (widget.notice case final notice?) {
      WidgetsBinding.instance.addPostFrameCallback((_) => tell(notice));
    }
  }

  void takeScreenshots() => listenForScreenshots(
    taken: (png, at) => nav.docs.adding = nav.docs.adding.then(
      (_) => addScreenshot(nav.docs, png, at),
    ),
    failed: tell,
  );

  @override
  void dispose() {
    lifecycle.dispose();
    HardwareKeyboard.instance.removeHandler(onKey);
    nav.dispose();
    super.dispose();
  }

  void tell(String text) {
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..clearSnackBars()
      ..showSnackBar(SnackBar(content: Text(text)));
  }

  /// Shows a stored file, if it is an image or a PDF.
  Future<void> view(String id, String name) async {
    if (!canShow(name)) return tell('Only images and PDFs can be shown');
    await showFile(context, widget.vault, id, name, top: TitleStrip.beside);
  }

  /// Asks for another name for a page, and before it merges pages.
  Future<void> renamePage(String name) => askName(
    context,
    title: 'Rename page',
    action: 'Rename',
    name: name,
    note: 'Every link to it, and the pages under it, change too.',
    run: (to) async {
      final question = await nav.rename(name, to, merge: false);
      if (question == null) return true;
      if (!mounted || !await askMerge(question)) return false;
      await nav.rename(name, to, merge: true);
      return true;
    },
  );

  Future<bool> askMerge(String question) async {
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(question),
        content: const Text(
          "The blocks go to the end of that page. This can't be undone.",
        ),
        actions: [
          TextButton(
            autofocus: true,
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Merge'),
          ),
        ],
      ),
    );
    return sure ?? false;
  }

  Future<void> newGraph() async {
    int? made;
    await askName(
      context,
      title: 'New graph',
      action: 'Create',
      run: (name) async {
        made = await widget.vault.createGraph(name: name);
        return true;
      },
    );
    if (made case final made?) await openGraph(made);
  }

  Future<void> renameGraph(String name) => askName(
    context,
    title: 'Rename graph',
    action: 'Rename',
    name: name,
    run: (to) async {
      await widget.vault.renameGraph(name: to);
      return true;
    },
  );

  Future<void> importLogseq() async {
    final path = await chooseExport();
    if (path == null || !mounted) return;
    ImportedGraph? made;
    await askName(
      context,
      title: 'Import into a new graph',
      action: 'Import',
      name: graphNameFor(path: path),
      note:
          'Your other graphs are not touched. Images and other files come in '
          'too, if the folder assets is beside the .edn file.',
      run: (name) async {
        made = await nav.docs.afterAdding(
          () => widget.vault.importLogseq(path: path, graph: name),
        );
        return true;
      },
    );
    if (made case final made?) await openGraph(made.graph, made.notice);
  }

  /// Saves, then opens another graph on today's journal.
  Future<void> openGraph(int graph, [String? notice]) async {
    // What is typed from here on would go to the graph that closes.
    FocusManager.instance.primaryFocus?.unfocus();
    if (!await saveAll(() async {
      tell("Couldn't save, so nothing opened");
      return false;
    })) {
      return;
    }
    final Vault next;
    try {
      next = await widget.vault.openGraph(id: graph);
    } catch (problem) {
      stay();
      return tell('$problem');
    }
    await letGo();
    widget.onGraph(next, notice);
  }

  /// Cmd+F searches, Ctrl-O goes back and Cmd+comma shows the options,
  /// wherever the cursor is.
  bool onKey(KeyEvent event) {
    // Not under a box or a file that is open.
    if (event is! KeyDownEvent ||
        leaving ||
        ModalRoute.of(context)?.isCurrent == false) {
      return false;
    }
    final keys = HardwareKeyboard.instance;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.keyF when commandPressed:
        search();
      case LogicalKeyboardKey.keyO when keys.isControlPressed:
        nav.back();
      case LogicalKeyboardKey.comma when commandPressed:
        showOptions(context, tell);
      default:
        return false;
    }
    return true;
  }

  Future<void> search() async {
    if (searching) return;
    searching = true;
    final place = await showSearchBox(context, nav.docs);
    searching = false;
    if (place == null) return;
    await nav.goTo(place.page, block: place.block, at: place.at);
  }

  /// The app is quitting, or another graph is opening: no more is written.
  bool leaving = false;

  Future<AppExitResponse> beforeQuit() async {
    if (!await saveAll(quitUnsaved)) return AppExitResponse.cancel;
    await letGo();
    return AppExitResponse.exit;
  }

  /// Saves everything, to leave. If something could not be saved, `anyway`
  /// decides. False to stay.
  Future<bool> saveAll(Future<bool> Function() anyway) async {
    // Asked again while the first one still saves, or waits for an answer.
    if (leaving) return false;
    setState(() => leaving = true);
    await stopScreenshots();
    // A file that is half stored would be lost.
    await nav.docs.adding;
    if (await nav.docs.close() || await anyway()) return true;
    stay();
    return false;
  }

  void stay() {
    if (mounted) setState(() => leaving = false);
    takeScreenshots();
  }

  /// Ends what still uses the database, and closes it here.
  Future<void> letGo() async {
    await nav.docs.pictures.stop();
    nav.lists.stop();
    widget.vault.dispose();
  }

  /// Something could not be saved: asks whether to quit all the same.
  Future<bool> quitUnsaved() async {
    final unsaved = nav.docs.unsaved;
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

  @override
  Widget build(BuildContext context) => Scaffold(
    body: AbsorbPointer(
      absorbing: leaving,
      child: DropArea(
        docs: nav.docs,
        child: Row(
          children: [
            Expanded(
              child: Column(
                children: [
                  ListenableBuilder(
                    listenable: nav,
                    builder: (context, _) => strip(),
                  ),
                  Expanded(
                    child: Contents(nav: nav, journal: journal),
                  ),
                ],
              ),
            ),
            SideBar(nav: nav, onSearch: search),
          ],
        ),
      ),
    ),
  );

  /// Back and forward, and the way up to today.
  Widget strip() => TitleStrip(
    child: Stack(
      alignment: Alignment.center,
      children: [
        Row(
          children: [
            const SizedBox(width: TitleStrip.buttons),
            StripButton(
              Icons.arrow_back,
              'Back  ⌃O',
              nav.trail.isEmpty ? null : nav.back,
            ),
            StripButton(
              Icons.arrow_forward,
              'Forward',
              nav.ahead.isEmpty ? null : nav.forward,
            ),
            if (!nav.onJournal)
              StripButton(
                Icons.menu_book,
                'Back to journal',
                () => nav.goTo(journal.currentState!.name),
              ),
            const Spacer(),
            GraphMenu(
              vault: widget.vault,
              onOpen: openGraph,
              onNew: newGraph,
              onRename: renameGraph,
              onImport: importLogseq,
              onOptions: () => showOptions(context, tell),
            ),
            const SizedBox(width: 8),
          ],
        ),
        // Over an older day: the way back up to today.
        if (nav.onJournal)
          ValueListenableBuilder(
            valueListenable: nav.day,
            builder: (context, day, _) => day == 0
                ? const SizedBox.shrink()
                : FilledButton.tonalIcon(
                    style: FilledButton.styleFrom(
                      minimumSize: const Size(0, 32),
                      padding: const EdgeInsets.symmetric(horizontal: 14),
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    ),
                    onPressed: () => nav.goTo(dayName(nav.today)),
                    icon: const Icon(Icons.arrow_upward, size: 16),
                    label: const Text("Today's journal"),
                  ),
          ),
      ],
    ),
  );
}
