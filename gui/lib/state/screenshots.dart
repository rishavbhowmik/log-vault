// Pictures of the screen, and where they go.
import 'dart:typed_data';

import 'days.dart';
import 'docs.dart';

/// Stores the picture, then points at it from a block of its own at the end of
/// the journal of the day it was taken. The text of the block says when.
Future<void> addScreenshot(Docs docs, Uint8List png, DateTime at) async {
  final day = dayName(at);
  final time = at.toString().substring(11, 19);
  final name = 'Screenshot $day at ${time.replaceAll(':', '.')}.png';
  // It stays in memory until the picture is in.
  final page = docs.use(day);
  try {
    final id = await docs.vault.addContents(contents: png, name: name);
    await docs.read([id]);
    await page.ready;
    if (page.loaded) {
      page.addFile(id, null, own: true, label: 'Screenshot $day $time');
      await page.save();
      docs.tell(
        page.dirty
            ? page.status.value
            : 'Screenshot added to the journal of $day',
      );
    } else {
      docs.tell("Couldn't open the journal of $day. $name is in Files.");
    }
  } catch (problem) {
    docs.tell("Couldn't add $name: $problem");
  }
  // Also when no block points at it: it is in the list of files.
  docs.onSaved();
  docs.release(page);
}
