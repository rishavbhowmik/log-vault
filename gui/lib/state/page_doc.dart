// A page, and a block of another page that is shown on it or opened alone.
import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show Int64List;

import '../src/rust/api.dart';
import 'blocks_doc.dart';

/// A page: its own blocks, and the blocks elsewhere that link to it.
class PageDoc extends BlocksDoc {
  PageDoc(super.docs, this.name) {
    ready = load();
  }

  /// How many linked blocks are shown at first, and added by "more".
  static const linkedStep = 30;

  final String name;

  @override
  final steps = Steps();

  /// The blocks the cursor was in last, if they are as it left them.
  BlocksDoc? lastIn;

  @override
  String get source => name;

  /// Done when everything is read, or could not be.
  late final Future<void> ready;

  /// How many places on screen show it.
  int users = 0;

  /// The pages under it, as a tree.
  List<PageUnder> under = const [];

  List<LinkedDoc> linked = [];
  int linkedTotal = 0;
  int linkedLimit = linkedStep;

  /// The list of linked blocks changed, or the pages under this one.
  final linkedChanges = ValueNotifier(0);

  @override
  Future<List<PageBlock>?> read() => vault.loadPage(name: name);

  @override
  Future<bool> store(List<PageBlock> blocks) async {
    await vault.savePage(name: name, blocks: blocks);
    return true;
  }

  Future<void> load() => docs.inOrder(() async {
    try {
      final blocks = await vault.loadPage(name: name);
      await docs.know(blocks);
      if (disposed) return;
      start(blocks);
      await readLinked();
    } catch (problem) {
      if (!disposed) status.value = 'Database error: $problem';
    }
  });

  /// Reads which blocks link here. With `keep`, one that no longer does
  /// stays: it was just edited in front of you.
  Future<void> readLinked({bool keep = false}) async {
    final found = await vault.loadLinked(name: name, limit: linkedLimit);
    await docs.know(found.first.expand((one) => one.blocks));
    if (disposed) return;
    // A box can hold more blocks than the one it is for: those made in it.
    final old = {
      for (final doc in linked)
        for (final root in doc.roots) root.toInt(): doc,
    };
    // Each box once, also when two of its blocks link here.
    final next = {
      for (final one in found.first)
        old[one.roots.first.toInt()] ?? LinkedDoc(docs, one, steps),
    }.toList();
    for (final doc in linked.where((doc) => !next.contains(doc)).toList()) {
      if (keep || doc.dirty) {
        next.insert(linked.indexOf(doc).clamp(0, next.length), doc);
      } else {
        WidgetsBinding.instance.addPostFrameCallback((_) => doc.dispose());
      }
    }
    linkedTotal = found.total;
    if (listEquals(next, linked) && listEquals(found.under, under)) return;
    linked = next;
    under = found.under;
    linkedChanges.value++;
  }

  void drop(LinkedDoc doc) {
    linked = [
      for (final one in linked)
        if (one != doc) one,
    ];
    linkedChanges.value++;
    WidgetsBinding.instance.addPostFrameCallback((_) => doc.dispose());
  }

  /// Puts the cursor where it was left. On a first visit: in an empty block
  /// at the end of a journal, or in the first block of another page.
  void resume({required bool journal}) {
    if (!loaded) return;
    final last = lastIn;
    if (last != null && !last.disposed) {
      final was = last.now;
      final row = last.rows.where((row) => row.id == was.cursorId).firstOrNull;
      if (row != null) return last.focusRow(row, was.cursorAt);
    }
    journal ? writeAtEnd() : focusRow(rows.first, 0);
  }

  void moreLinked() {
    linkedLimit += linkedStep;
    docs.inOrder(() => readLinked(keep: true));
  }

  /// Saves the page and its linked blocks, as it is being left.
  Future<void> leave() async {
    for (final doc in linked.toList()) {
      await doc.save(leaving: true);
    }
    await save(leaving: true);
  }

  bool get unsaved => dirty || linked.any((doc) => doc.dirty);

  @override
  void dispose() {
    for (final doc in linked) {
      doc.dispose();
    }
    linkedChanges.dispose();
    super.dispose();
  }
}

/// A block on another page that links to the open one, or a block that is
/// opened alone. It is edited where it is stored: nothing is copied.
class LinkedDoc extends BlocksDoc {
  LinkedDoc(super.docs, LinkedBlocks found, this.steps)
    : source = found.source,
      above = found.above,
      _first = found.blocks.first.id,
      roots = found.roots {
    start(found.blocks);
  }

  final String _first;

  /// The block the box is for. Another one can be above it by now.
  String get block =>
      rows.any((row) => row.id == _first) ? _first : rows.first.id;

  @override
  final Steps steps;

  @override
  final String source;

  /// The blocks above it, which are only shown.
  List<Target> above;
  Int64List roots;

  /// Emptied, it is deleted from its page, but only when you leave.
  @override
  bool get waits => rows.every((row) => row.text.text.trim().isEmpty);

  @override
  Future<List<PageBlock>?> read() async {
    final found = await vault.reloadLinked(block: block);
    if (found == null || found.source != source) return null;
    above = found.above;
    roots = found.roots;
    return found.blocks;
  }

  @override
  Future<bool> store(List<PageBlock> blocks) async {
    final saved = await vault.saveLinked(roots: roots, blocks: blocks);
    if (saved != null && saved.isNotEmpty) roots = saved;
    return saved != null;
  }
}
