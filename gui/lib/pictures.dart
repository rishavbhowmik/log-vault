// Small pictures of stored files, made in the background. The system reads
// the formats (Pictures.swift); a file is only ever read into memory.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'page_doc.dart';
import 'src/rust/api.dart';

const pictureChannel = MethodChannel('log-vault/pictures');

const _images = {
  'png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'heic', 'heif', 'tif', 'tiff', //
};

String _ending(String name) => name.split('.').last.toLowerCase();

bool isPdf(String name) => _ending(name) == 'pdf';

/// Whether the app can show this file. The end of its name says what it is.
bool canShow(String name) => isPdf(name) || _images.contains(_ending(name));

class Pictures {
  Pictures(this.vault);

  /// The longer side, in pixels.
  static const size = 800;

  /// A file with more bytes gets no picture: it would be in memory whole.
  static const most = 200 * 1000 * 1000;

  /// How many are kept in memory.
  static const kept = 100;

  static final none = Uint8List(0);

  final Vault vault;

  /// The one asked for last is at the end.
  final _here = <String, Uint8List>{};

  /// What is still to make. The newest wish is at the end, and is made first.
  final _wanted = <String, ({String name, Completer<Uint8List> made})>{};
  Future<void>? _work;
  bool _stopped = false;

  /// The picture, if it is in memory.
  Uint8List? here(String id) => _here[id];

  /// The picture of a file. Empty if none can be made.
  Future<Uint8List> of(String id, String name) async {
    if (_here.remove(id) case final picture?) return _keep(id, picture);
    if (_wanted.remove(id) case final wish?) {
      _wanted[id] = wish;
      return wish.made.future;
    }
    try {
      final stored = await vault.thumbnail(id: id);
      if (stored != null) return _keep(id, stored);
    } catch (_) {
      return none;
    }
    // Another one may have asked meanwhile.
    final wish = _wanted[id] ??= (name: name, made: Completer<Uint8List>());
    _work ??= _make().whenComplete(() => _work = null);
    return wish.made.future;
  }

  Uint8List _keep(String id, Uint8List picture) {
    _here[id] = picture;
    if (_here.length > kept) _here.remove(_here.keys.first);
    return picture;
  }

  /// One at a time. Saving a text never waits for this.
  Future<void> _make() async {
    while (_wanted.isNotEmpty && !_stopped) {
      final id = _wanted.keys.last;
      final wish = _wanted[id]!;
      var picture = none;
      try {
        final file = await vault.fileContents(id: id, most: most);
        if (file != null && !_stopped) {
          final made = await pictureChannel.invokeMethod<Uint8List>(
            'thumbnail',
            {'file': file, 'pdf': isPdf(wish.name), 'size': size},
          );
          picture = made ?? none;
          await vault.keepThumbnail(id: id, picture: picture);
        }
      } catch (_) {
        // Tried again when the app is next started.
      }
      _wanted.remove(id);
      wish.made.complete(_keep(id, picture));
    }
  }

  /// Makes no more. Done when nothing uses the database any longer.
  Future<void> stop() async {
    _stopped = true;
    await _work;
  }
}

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
