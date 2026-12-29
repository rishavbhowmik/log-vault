// Small pictures of files: below a block, and in lists.
import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../src/rust/api.dart';
import '../state/blocks_doc.dart';
import '../state/docs.dart';
import '../state/pictures.dart';

/// The pictures of the files a block points at, below its text.
class BlockPictures extends StatelessWidget {
  const BlockPictures({super.key, required this.row, required this.docs});

  final BlockRow row;
  final Docs docs;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([row.text, docs.targets]),
    builder: (context, _) {
      final files = {
        for (final link in row.text.spans)
          if (link.kind == LinkKind.file)
            if (docs.targets.value[link.target] case final name?
                when canShow(name))
              link.target: name,
      };
      if (files.isEmpty) return const SizedBox.shrink();
      return Wrap(
        spacing: 8,
        children: [
          for (final MapEntry(key: id, value: name) in files.entries)
            Picture(
              key: ValueKey(id),
              docs: docs,
              id: id,
              name: name,
              height: 180,
            ),
        ],
      );
    },
  );
}

/// A file in a list: its picture in a square, or an icon. A click on it goes
/// to the row it is in.
class FileIcon extends StatelessWidget {
  const FileIcon({
    super.key,
    required this.docs,
    required this.id,
    required this.name,
    required this.size,
  });

  final Docs docs;
  final String id;
  final String name;
  final double size;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: SizedBox.square(
      dimension: size,
      child: Center(
        child: canShow(name)
            ? Picture(
                key: ValueKey(id),
                docs: docs,
                id: id,
                name: name,
                height: size - 8,
              )
            : Icon(
                Icons.insert_drive_file_outlined,
                size: (size - 8).clamp(0, 24),
              ),
      ),
    ),
  );
}

/// One small picture. A click shows the file.
class Picture extends StatefulWidget {
  const Picture({
    super.key,
    required this.docs,
    required this.id,
    required this.name,
    required this.height,
  });

  final Docs docs;
  final String id;
  final String name;
  final double height;

  @override
  State<Picture> createState() => _PictureState();
}

class _PictureState extends State<Picture> {
  late Uint8List? picture = widget.docs.pictures.here(widget.id);

  @override
  void initState() {
    super.initState();
    if (picture != null) return;
    widget.docs.pictures.of(widget.id, widget.name).then((made) {
      if (mounted) setState(() => picture = made);
    });
  }

  @override
  Widget build(BuildContext context) {
    final picture = this.picture;
    if (picture != null && picture.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: () => widget.docs.onView(widget.id, widget.name),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(6),
            // The room is there from the start, so nothing moves later.
            child: picture == null
                ? SizedBox(
                    height: widget.height,
                    width: widget.height,
                    child: ColoredBox(
                      color: Theme.of(context).colorScheme.surfaceContainerHigh,
                    ),
                  )
                : Image.memory(
                    picture,
                    height: widget.height,
                    cacheHeight:
                        (widget.height * MediaQuery.devicePixelRatioOf(context))
                            .round(),
                    fit: BoxFit.contain,
                    gaplessPlayback: true,
                    semanticLabel: widget.name,
                  ),
          ),
        ),
      ),
    );
  }
}
