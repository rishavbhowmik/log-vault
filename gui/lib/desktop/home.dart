// The window of the desktop app: what is open, and the bar on the right.
import 'dart:ui' show AppExitResponse;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../platform/keys.dart';
import '../platform/screenshots.dart';
import '../src/rust/api.dart';
import '../state/days.dart';
import '../state/navigation.dart';
import '../state/pictures.dart';
import '../state/screenshots.dart';
import '../widgets/contents.dart';
import '../widgets/drops.dart';
import '../widgets/journal.dart';
import '../widgets/link_box.dart';
import '../widgets/search.dart';
import '../widgets/viewer.dart';
import 'side_bar.dart';
import 'title_strip.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.vault});

  final Vault vault;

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
  }

  void takeScreenshots() => listenForScreenshots(
    taken: (png, at) => nav.docs.adding = nav.docs.adding.then(
      (_) => addScreenshot(nav.docs, dayName(nav.today), png, at),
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

  /// Cmd+F searches, and Ctrl-O goes back, wherever the cursor is.
  bool onKey(KeyEvent event) {
    // Not under a box or a file that is open.
    if (event is! KeyDownEvent || ModalRoute.of(context)?.isCurrent == false) {
      return false;
    }
    final keys = HardwareKeyboard.instance;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.keyF when commandPressed:
        search();
      case LogicalKeyboardKey.keyO when keys.isControlPressed:
        nav.back();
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

  bool quitting = false;

  Future<AppExitResponse> beforeQuit() async {
    // Asked again while the first one still saves, or waits for an answer.
    if (quitting) return AppExitResponse.cancel;
    quitting = true;
    await stopScreenshots();
    // A file that is half stored would be lost.
    await nav.docs.adding;
    if (!await nav.docs.close() && !await quitUnsaved()) {
      quitting = false;
      takeScreenshots();
      return AppExitResponse.cancel;
    }
    await nav.docs.pictures.stop();
    nav.lists.stop();
    widget.vault.dispose();
    return AppExitResponse.exit;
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
    body: DropArea(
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
