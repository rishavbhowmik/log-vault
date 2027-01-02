// Small pictures of stored files, made in the background. The system reads
// the formats; a file is only ever read into memory.
import 'dart:async';
import 'dart:typed_data';

import '../platform/pictures.dart';
import '../src/rust/api.dart';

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
          final made = await smallPicture(
            file,
            pdf: isPdf(wish.name),
            size: size,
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
