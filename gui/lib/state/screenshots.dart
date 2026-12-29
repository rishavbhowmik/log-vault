// Pictures of the screen, and where they go.
import 'dart:typed_data';

import 'docs.dart';

/// Stores the picture, then points at it from a block of its own at the end of
/// `journal`. The text of the block says when it was taken.
Future<void> addScreenshot(
  Docs docs,
  String journal,
  Uint8List png,
  DateTime at,
) async {
  final [day, time] = at.toString().substring(0, 19).split(' ');
  final name = 'Screenshot $day at ${time.replaceAll(':', '.')}.png';
  // It stays in memory until the picture is in.
  final page = docs.use(journal);
  try {
    final id = await docs.vault.addContents(contents: png, name: name);
    await docs.read([id]);
    await page.ready;
    if (page.loaded) {
      page.addFile(id, null, own: true, label: 'Screenshot $day $time');
      await page.save();
      docs.tell(
        page.dirty ? page.status.value : "Screenshot added to today's journal",
      );
    } else {
      docs.tell("Couldn't open today's journal. $name is in Files.");
    }
  } catch (problem) {
    docs.tell("Couldn't add $name: $problem");
  }
  // Also when no block points at it: it is in the list of files.
  docs.onSaved();
  docs.release(page);
}
