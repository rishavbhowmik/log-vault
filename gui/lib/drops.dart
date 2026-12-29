// Files dragged into the window. The window itself (MainFlutterWindow.swift)
// tells where they are; they are stored in the database, and a block points
// at each of them.
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';

import 'page_doc.dart';
import 'src/rust/api.dart';

/// A place where files can be dropped. It is marked while they are over it.
class DropTarget extends StatelessWidget {
  const DropTarget({super.key, this.doc, this.row, required this.child});

  final BlocksDoc? doc;

  /// Null is beside the blocks.
  final BlockRow? row;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final doc = this.doc;
    if (doc == null) return child;
    final DropPlace place = (doc: doc, row: row);
    return MetaData(
      metaData: place,
      child: ValueListenableBuilder(
        valueListenable: doc.docs.over,
        // Drawn over it, so nothing moves.
        builder: (context, over, child) => DecoratedBox(
          position: DecorationPosition.foreground,
          decoration: BoxDecoration(
            border: over == place
                ? Border.all(color: Theme.of(context).colorScheme.primary)
                : null,
            borderRadius: BorderRadius.circular(4),
          ),
          child: child,
        ),
        child: child,
      ),
    );
  }
}

class DropArea extends StatefulWidget {
  const DropArea({super.key, required this.docs, required this.child});

  final Docs docs;
  final Widget child;

  @override
  State<DropArea> createState() => _DropAreaState();
}

class _DropAreaState extends State<DropArea> {
  static const channel = MethodChannel('log-vault/drops');

  Docs get docs => widget.docs;

  @override
  void initState() {
    super.initState();
    channel.setMethodCallHandler(heard);
  }

  @override
  void dispose() {
    channel.setMethodCallHandler(null);
    super.dispose();
  }

  Future<void> heard(MethodCall call) async {
    switch (call.method) {
      case 'over':
        docs.over.value = find(call.arguments as List);
      case 'out':
        docs.over.value = null;
      case 'drop':
        docs.over.value = null;
        final drop = call.arguments as Map;
        final place = find(drop['at'] as List);
        if (place == null) return;
        final files = [
          for (final [String path, String name] in drop['files'] as List)
            (path: path, name: name),
        ];
        docs.adding = docs.adding.then((_) => add(place, files));
    }
  }

  /// What is at this place of the window.
  DropPlace? find(List at) {
    final [x as num, y as num] = at;
    final hit = HitTestResult();
    WidgetsBinding.instance.hitTestInView(
      hit,
      Offset(x.toDouble(), y.toDouble()),
      View.of(context).viewId,
    );
    for (final entry in hit.path) {
      if (entry.target case RenderMetaData(:final DropPlace metaData)) {
        return metaData.doc.loaded ? metaData : null;
      }
    }
    return null;
  }

  /// Stores the files, then points at them: each in a block of its own, but
  /// the first one at the end of the block it was dropped on.
  Future<void> add(
    DropPlace place,
    List<({String path, String name})> files,
  ) async {
    var (:doc, :row) = place;
    // The page stays in memory until all are in.
    final page = doc is PageDoc && !doc.disposed ? docs.use(doc.name) : null;
    var own = false;
    for (final (:path, :name) in files) {
      if (!doc.disposed) doc.status.value = 'Adding $name…';
      try {
        final same = await docs.vault.sameFile(path: path);
        final again = same == null || !mounted ? true : await ask(name, same);
        if (again == null) {
          if (!doc.disposed) doc.status.value = '';
          continue;
        }
        final id = again
            ? await docs.vault.addFile(path: path, name: name)
            : same.id;
        await docs.read([id]);
        if (doc.disposed) {
          docs.tell('The block is gone. $name is in Files.');
          continue;
        }
        row = doc.addFile(id, row, own: own);
        own = true;
      } catch (problem) {
        if (!doc.disposed) doc.status.value = '';
        docs.tell("Couldn't add $name: $problem");
      }
    }
    if (!doc.disposed) await doc.save();
    // Also when no block points at it: it is in the list of files.
    docs.onSaved();
    if (page != null) docs.release(page);
  }

  /// Whether to store a file `again` that is stored as `same`. Null is not to
  /// add it at all.
  Future<bool?> ask(String name, StoredFile same) => showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text('$name is stored already'),
      content: Text('As ${same.name}\n${same.about}'),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        TextButton(
          onPressed: () => Navigator.pop(context, true),
          child: const Text('Store it again'),
        ),
        FilledButton(
          autofocus: true,
          onPressed: () => Navigator.pop(context, false),
          child: const Text('Use the stored one'),
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) => widget.child;
}
