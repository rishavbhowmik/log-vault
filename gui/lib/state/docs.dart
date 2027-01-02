// The pages that are in memory: those on screen, and a few used last.
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../src/rust/api.dart';
import 'blocks_doc.dart';
import 'linked_text.dart';
import 'page_doc.dart';
import 'pictures.dart';

/// Where files can be dropped: on a block, or beside the blocks of a page.
typedef DropPlace = ({BlocksDoc doc, BlockRow? row});

/// The pages kept in memory: those on screen, and a few used last.
class Docs {
  Docs(
    this.vault, {
    required this.onSaved,
    required this.onOpen,
    required this.onZoom,
    required this.onLinks,
    required this.onView,
    required this.onRename,
    required this.tell,
  });

  /// How many pages that are not on screen are kept, with their undo.
  static const kept = 8;

  final Vault vault;
  final VoidCallback onSaved;

  /// Opens a page, with the cursor in a block of it if one is given.
  final void Function(String name, {String? block}) onOpen;

  /// Opens a block alone.
  final void Function(String block) onZoom;

  /// Shows the links of a block, to open one.
  final void Function(BlockRow row) onLinks;

  /// Shows a stored file.
  final void Function(String id, String name) onView;

  /// Asks for another name for a page.
  final void Function(String name) onRename;

  /// Shows a message for a moment.
  final void Function(String text) tell;

  late final pictures = Pictures(vault);

  /// The block that is open alone, if one is.
  LinkedDoc? view;

  /// The one asked for last is at the end.
  final open = <String, PageDoc>{};

  /// The recent pages, for a link that has no name yet.
  List<String> recent = const [];

  /// What the references on screen show, by the id of the block or file.
  final targets = ValueNotifier<Map<String, String>>(const {});

  /// The files being stored now, if any. Never fails.
  Future<void> adding = Future.value();

  /// Does what quitting waits for, after the files that are being stored.
  Future<T> afterAdding<T>(Future<T> Function() work) {
    final done = adding.then((_) => work());
    adding = done.then((_) {}, onError: (Object _) {});
    return done;
  }

  /// Where files would land if they were let go now. See `drops.dart`.
  final over = ValueNotifier<DropPlace?>(null);

  /// Where up and down are heading, from the left of the window, while they
  /// go from block to block.
  double? column;

  /// What was copied or cut here. It never goes to the system's clipboard,
  /// which other programs can read.
  String? _copied;

  /// What the system's clipboard held then. If it holds something else now,
  /// that was copied later, in another program.
  String? _systemThen;

  Future<void> copy(String text) async {
    _copied = text;
    _systemThen = await _system();
  }

  Future<String?> get copied async {
    final system = await _system();
    return _copied != null && system == _systemThen ? _copied : system;
  }

  static Future<String?> _system() async =>
      (await Clipboard.getData(Clipboard.kTextPlain))?.text;

  Future<void> _last = Future.value();
  BlocksDoc? _current;

  /// Reading and saving, one after another: what is read is never older
  /// than what was saved before.
  Future<void> inOrder(Future<void> Function() work) =>
      _last = _last.then((_) => work()).catchError((Object _) {});

  /// The page, for a place on screen. Give it back with [release].
  PageDoc use(String name) {
    final old = open.remove(name);
    final doc = old ?? PageDoc(this, name);
    open[name] = doc;
    // Links to it may have been written since.
    if (old != null && doc.users == 0) inOrder(doc.readLinked);
    doc.users++;
    return doc;
  }

  void release(PageDoc doc) {
    doc.users--;
    if (doc.users > 0) return;
    // Another page has its place since a rename.
    if (open[doc.name] != doc) return doc.dispose();
    doc.leave().then((_) => trim());
  }

  /// The cursor is in these blocks now. Those it left are saved at once.
  void nowIn(BlocksDoc doc) {
    final before = _current;
    _current = doc;
    pageOf(doc)?.lastIn = doc;
    if (before == null || before == doc || before.disposed) return;
    before.run = null;
    doc.run = null;
    before.save();
  }

  /// The page on screen that shows these blocks. Null for a block alone.
  PageDoc? pageOf(BlocksDoc doc) => open.values
      .where((page) => page == doc || page.linked.contains(doc))
      .firstOrNull;

  /// Every block of the page these are on, top to bottom, with its box.
  List<({BlocksDoc doc, BlockRow row})> around(BlocksDoc doc) {
    final page = pageOf(doc);
    return [
      for (final BlocksDoc box in page == null ? [doc] : [page, ...page.linked])
        for (final row in box.rows) (doc: box, row: row),
    ];
  }

  void zoom(BlockRow row) {
    if (row.text.text.trim().isEmpty) {
      return tell("An empty block can't be opened");
    }
    onZoom(row.id);
  }

  /// Blocks were saved: every other place that shows blocks of the same page
  /// reads them again, or it would save its old ones over them later.
  Future<void> changed(BlocksDoc saved) async {
    if (view case final view? when view != saved) {
      if (view.source == saved.source) await view.reload();
    }
    for (final page in open.values.toList()) {
      if (page != saved && page.source == saved.source) await page.reload();
      for (final doc in page.linked.toList()) {
        if (doc == saved || doc.source != saved.source) continue;
        if (!await doc.reload() && !doc.dirty) page.drop(doc);
      }
      final inside = page == saved || page.linked.contains(saved);
      if (page.users > 0 && page.loaded) await page.readLinked(keep: inside);
    }
    if (targets.value.isNotEmpty) await read(targets.value.keys.toList());
    onSaved();
  }

  /// Pages were renamed: `name` gives the name a page has now. Those with
  /// another one are let go, and so are those off screen. The others are read
  /// again, as links in them may have changed.
  Future<void> renamed(String Function(String) name) => inOrder(() async {
    for (final page in open.values.toList()) {
      if (page.users == 0 || name(page.name) != page.name) {
        open.remove(page.name);
        if (page.users == 0) page.dispose();
        continue;
      }
      await page.reload();
      for (final doc in page.linked.toList()) {
        name(doc.source) == doc.source ? await doc.reload() : page.drop(doc);
      }
      await page.readLinked();
    }
    if (targets.value.isNotEmpty) await read(targets.value.keys.toList());
    onSaved();
  });

  /// Reads what the references in these blocks show.
  void want(BlocksDoc doc) =>
      _readNew(doc.rows.expand((row) => row.text.spans));

  /// The same before the blocks are on screen, so they don't change there.
  Future<void> know(Iterable<PageBlock> blocks) =>
      _readNew(blocks.expand((block) => LinkedText.linksIn(block.text)));

  Future<void> _readNew(Iterable<LinkSpan> links) async {
    final ids = {
      for (final link in links)
        if (hasTarget(link)) link.target,
    }.difference(targets.value.keys.toSet());
    if (ids.isNotEmpty) await read(ids.toList());
  }

  /// One without a text is kept as empty: it is shown as it is written.
  Future<void> read(List<String> ids) async {
    final found = await vault.targets(ids: ids);
    targets.value = {
      ...targets.value,
      for (final id in ids) id: '',
      for (final target in found) target.id: target.text,
    };
  }

  /// Opens what a link points at.
  Future<void> follow(LinkSpan link) async {
    switch (link.kind) {
      case LinkKind.page:
        return onOpen(link.target);
      case LinkKind.file:
        final name = targets.value[link.target] ?? '';
        if (name.isEmpty) return tell('The file was deleted');
        return onView(link.target, name);
      case LinkKind.web:
        try {
          await openAddress(address: link.target);
        } catch (problem) {
          tell('$problem');
        }
        return;
      case LinkKind.block:
    }
    final page = await vault.pageOf(block: link.target);
    if (page == null) return tell('That no longer exists');
    onZoom(link.target);
  }

  /// Lets go of the oldest pages that are off screen.
  Future<void> trim() async {
    final idle = open.values.where((doc) => doc.users == 0).toList();
    for (final doc in idle.take(idle.length > kept ? idle.length - kept : 0)) {
      await doc.leave();
      // It may be on screen again. One that can't be saved is kept.
      if (doc.users > 0 || doc.unsaved || open[doc.name] != doc) continue;
      open.remove(doc.name);
      doc.dispose();
    }
  }

  /// Saves everything it can. False if something could not be saved: see
  /// [unsaved].
  Future<bool> close() async {
    await view?.save(leaving: true);
    for (final doc in open.values.toList()) {
      await doc.leave();
    }
    await _last;
    return unsaved.isEmpty;
  }

  /// The pages, linked boxes and the block alone with text that is not saved.
  List<BlocksDoc> get unsaved => [
    for (final BlocksDoc doc in [
      ?view,
      for (final page in open.values) ...[page, ...page.linked],
    ])
      if (doc.dirty) doc,
  ];
}
