// The list of every stored file. It is the only place to delete one.
import 'package:flutter/material.dart';

import '../src/rust/api.dart';
import '../state/days.dart';
import '../state/docs.dart';
import 'pictures.dart';

class FileList extends StatefulWidget {
  const FileList({super.key, required this.docs});

  final Docs docs;

  @override
  State<FileList> createState() => _FileListState();
}

class _FileListState extends State<FileList> {
  List<StoredFile>? files;
  String? problem;

  /// The file that is being deleted.
  String? going;

  @override
  void initState() {
    super.initState();
    read();
  }

  Future<void> read() async {
    try {
      // Files on their way in, and blocks that are not saved yet, count too.
      await widget.docs.adding;
      await widget.docs.close();
      final found = await widget.docs.vault.files();
      if (mounted) setState(() => files = found);
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    }
  }

  Future<void> delete(StoredFile file) async {
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Delete ${file.name}?'),
        content: Text(switch (file.blocks) {
          0 => "No block points at it. This can't be undone.",
          1 => "1 block points at it. This can't be undone.",
          final many => "$many blocks point at it. This can't be undone.",
        }),
        actions: [
          TextButton(
            autofocus: true,
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Delete'),
          ),
        ],
      ),
    );
    if (sure != true || !mounted) return;
    setState(() {
      going = file.id;
      problem = null;
    });
    try {
      await widget.docs.vault.deleteFile(id: file.id);
      await widget.docs.read([file.id]);
      widget.docs.onSaved();
    } catch (error) {
      if (mounted) setState(() => problem = '$error');
    }
    if (mounted) setState(() => going = null);
    await read();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final files = this.files;
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 820),
        child: Material(
          type: MaterialType.transparency,
          child: ListView.builder(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 64),
            itemCount: (files?.length ?? 0) + 1,
            itemBuilder: (context, index) => index == 0
                ? Padding(
                    padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text('Files', style: theme.textTheme.headlineSmall),
                        if (files != null && files.isEmpty)
                          const Padding(
                            padding: EdgeInsets.only(top: 16),
                            child: Text(
                              'Drag a file from the Finder onto a block.',
                            ),
                          ),
                        if (problem case final problem?)
                          Padding(
                            padding: const EdgeInsets.only(top: 16),
                            child: Text(problem),
                          ),
                      ],
                    ),
                  )
                : row(files![index - 1]),
          ),
        ),
      ),
    );
  }

  Widget row(StoredFile file) => ListTile(
    key: ValueKey(file.id),
    leading: FileIcon(
      docs: widget.docs,
      id: file.id,
      name: file.name,
      size: 40,
    ),
    onTap: () => widget.docs.onView(file.id, file.name),
    title: Text(file.name, maxLines: 1, overflow: TextOverflow.ellipsis),
    subtitle: Text(file.id == going ? 'Deleting…' : file.about),
    trailing: IconButton(
      tooltip: 'Delete',
      icon: const Icon(Icons.delete_outline),
      onPressed: going == null ? () => delete(file) : null,
    ),
  );
}

/// The day it was added: `2026-12-29`.
String dayAdded(StoredFile file) =>
    dayName(DateTime.fromMillisecondsSinceEpoch(file.added * 1000));
