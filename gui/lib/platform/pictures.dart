// What the system makes of images and PDFs (Pictures.swift). All in memory:
// nothing is written to disk.
import 'dart:math' as math;
import 'dart:typed_data' show Float64List;

import 'package:flutter/services.dart';

const _channel = MethodChannel('log-vault/pictures');

/// A PDF that is open, by a number the system knows it by.
typedef Pdf = ({int id, List<Size> pages});

/// The pixels of a page, 4 bytes each: blue, green, red, alpha.
typedef Drawn = ({int width, int height, Uint8List pixels});

/// An image, or the first page of a PDF, with `size` pixels on its longer
/// side. Null if it can't be read.
Future<Uint8List?> smallPicture(
  Uint8List file, {
  required bool pdf,
  required int size,
}) => _channel.invokeMethod<Uint8List>('thumbnail', {
  'file': file,
  'pdf': pdf,
  'size': size,
});

/// Opens a PDF, until [closePdf]. No `pdf` if it can't be read, or is
/// `locked` with a password of its own.
Future<({Pdf? pdf, bool locked})> openPdf(Uint8List file) async {
  final found = await _channel.invokeMapMethod<String, Object?>('open', {
    'file': file,
  });
  final id = found?['id'] as int?;
  if (id == null) return (pdf: null, locked: found?['locked'] == true);
  final sizes = found!['sizes']! as Float64List;
  final pages = [
    for (var i = 0; i + 1 < sizes.length; i += 2)
      Size(math.max(1, sizes[i]), math.max(1, sizes[i + 1])),
  ];
  return (pdf: (id: id, pages: pages), locked: false);
}

/// Draws a page, `width` pixels wide.
Future<Drawn?> drawPage(
  int pdf, {
  required int index,
  required int width,
}) async {
  final drawn = await _channel.invokeMapMethod<String, Object?>('page', {
    'id': pdf,
    'index': index,
    'width': width,
  });
  if (drawn == null) return null;
  return (
    width: drawn['width']! as int,
    height: drawn['height']! as int,
    pixels: drawn['pixels']! as Uint8List,
  );
}

void closePdf(int pdf) => _channel.invokeMethod<void>('close', {'id': pdf});
