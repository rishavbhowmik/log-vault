// What is open, and the way back and forward. How it is laid out is not known
// here, so a window and a phone can share it.
import 'dart:async';

import 'package:flutter/widgets.dart';

import '../src/rust/api.dart' hide moved;
import '../src/rust/api.dart' as rust show moved;
import 'blocks_doc.dart';
import 'days.dart';
import 'docs.dart';
import 'page_doc.dart';
import 'short_lists.dart';

/// The lists that fill the place of a page.
enum Listing { pages, files }

/// The journal on screen, as far as opening a day needs it.
abstract interface class JournalView {
  /// The page of the day that is shown.
  String get name;

  /// Goes to a day, by how many days ago it is.
  void show(int ago, {bool slowly, VoidCallback? then});
}

class Navigation extends ChangeNotifier {
  Navigation(
    Vault vault, {
    required this.journal,
    required void Function(BlockRow row) onLinks,
    required void Function(String id, String name) onView,
    required void Function(String name) onRename,
    required this.tell,
  }) {
    docs = Docs(
      vault,
      onSaved: () => lists.read(),
      onOpen: goTo,
      onZoom: zoom,
      onLinks: onLinks,
      onView: onView,
      onRename: onRename,
      tell: tell,
    );
    _clock = Timer.periodic(
      const Duration(minutes: 1),
      (_) => newDay(DateTime.now()),
    );
  }

  late final Docs docs;
  late final lists = ShortLists(docs);

  /// Null while it is not on screen yet.
  final JournalView? Function() journal;

  /// Shows a message for a moment.
  final void Function(String text) tell;

  /// Looked at every minute, so it is right soon after midnight, and after the
  /// computer slept.
  DateTime today = DateTime.now();
  late final Timer _clock;

  /// How many days ago the day on screen is.
  final day = ValueNotifier<int>(0);

  /// The open page. Null is the journal.
  String? page;

  /// The list that is open, if one is.
  Listing? all;

  /// The pages to go back to, the last one at the end.
  final trail = <String>[];

  /// The pages you came back from, for the way forward. The next is last.
  final ahead = <String>[];

  /// Counts what was opened: of two at once, the later one wins.
  int going = 0;

  bool disposed = false;

  /// Whether the journal is what is on screen.
  bool get onJournal => page == null && all == null && docs.view == null;

  /// The page that is open, or the day. Null for a list.
  String? get here => all != null ? null : page ?? journal()?.name;

  /// Moves today on, if `now` is a later day. What is on screen stays: the
  /// day there is only one more day ago. A clock that is set back changes
  /// nothing.
  void newDay(DateTime now) {
    final passed = daysBetween(today, now);
    if (passed <= 0) return;
    today = now;
    day.value += passed;
    notifyListeners();
  }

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
    notifyListeners();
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
    if (docs.view != view || disposed) return true;
    FocusManager.instance.primaryFocus?.unfocus();
    docs.view = null;
    notifyListeners();
    WidgetsBinding.instance.addPostFrameCallback((_) => view.dispose());
    return true;
  }

  /// Opens a block alone.
  Future<void> zoom(String block) async {
    if (docs.view?.block == block) {
      return tell('This block is already open');
    }
    final mine = ++going;
    // What is on screen is what opens.
    if (!await docs.close()) return tell("Couldn't save, so nothing opened");
    final found = await docs.vault.reloadLinked(block: block);
    if (found == null) return tell('That no longer exists');
    await docs.know(found.blocks);
    if (disposed || mine != going) return;
    remember();
    if (!await leaveView() || disposed || mine != going) return;
    final view = LinkedDoc(docs, found, Steps());
    FocusManager.instance.primaryFocus?.unfocus();
    docs.view = view;
    all = null;
    notifyListeners();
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
    final stored = await docs.vault.storedName(name: name);
    if (disposed || mine != going) return;
    if (keep && (docs.view != null || stored != here)) remember();
    if (!await leaveView() || disposed || mine != going) return;
    final doc = docs.use(stored);
    final day = dayOf(stored);
    final journalPage = dayName(DateTime.tryParse(stored) ?? today) == stored;
    void land() {
      if (disposed || mine != going || doc.disposed) return;
      final row = doc.rows.where((row) => row.id == block).firstOrNull;
      if (row == null) return doc.resume(journal: journalPage);
      doc.focusRow(row, at ?? row.text.text.length);
    }

    open(day == null ? stored : null);
    await doc.ready;
    if (day != null && mine == going) {
      journal()?.show(day, slowly: block == null, then: land);
    }
    // After the frame that shows it, the place on screen keeps it.
    await WidgetsBinding.instance.endOfFrame;
    if (day == null) land();
    docs.release(doc);
  }

  /// Gives a page another name. If that merges pages, it only does so with
  /// `merge`; else it gives the question to ask first.
  Future<String?> rename(String old, String to, {required bool merge}) =>
      docs.afterAdding(() async {
        // The names are changed in the database, so all text must be there.
        if (!await docs.close()) throw "Couldn't save, so nothing was renamed";
        final done = await docs.vault.renamePage(
          old: old,
          new_: to,
          merge: merge,
        );
        if (done.question != null) return done.question;
        String now(String name) =>
            rust.moved(name: name, old: old, new_: to.trim()) ?? name;
        for (final names in [trail, ahead]) {
          names.setAll(0, names.map(now).toList());
        }
        await docs.renamed(now);
        if (page case final open? when !disposed) {
          await goTo(now(open), keep: false);
        }
        if (done.notice case final notice?) tell(notice);
        return null;
      });

  Future<void> openAll(Listing list) async {
    going++;
    if (all == list && docs.view == null) return;
    remember();
    if (await leaveView() && !disposed) open(null, all: list);
  }

  /// How many days ago a journal is. Null for a page, and for a day to come.
  int? dayOf(String name) {
    final date = DateTime.tryParse(name);
    if (date == null || dayName(date) != name) return null;
    final day = daysBetween(date, today);
    return day >= 0 && day < journalDays ? day : null;
  }

  void open(String? name, {Listing? all}) {
    // Else the keys would still go to the page that is hidden now.
    FocusManager.instance.primaryFocus?.unfocus();
    page = name;
    this.all = all;
    notifyListeners();
  }

  @override
  void dispose() {
    disposed = true;
    _clock.cancel();
    day.dispose();
    lists.dispose();
    super.dispose();
  }
}
