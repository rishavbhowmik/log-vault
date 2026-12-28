// Does the bridge work? Makes a new encrypted database in the temp folder,
// writes a page, closes it, opens it again and reads the page back.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart';
import 'package:log_vault/src/rust/api.dart';
import 'package:log_vault/src/rust/frb_generated.dart';

Future<void> main() async {
  final library = Platform.script.resolve(
    '../rust/target/debug/liblv_bridge.dylib',
  );
  await RustLib.init(
    externalLibrary: ExternalLibrary.open(library.toFilePath()),
  );

  final folder = await Directory.systemTemp.createTemp('lv-gui-trial-');
  final path = '${folder.path}/trial.db';
  try {
    var vault = await Vault.create(
      path: path,
      password: 'correct horse',
      graph: 'Yoga',
    );
    await vault.savePage(
      name: '2026-12-29',
      blocks: [
        PageBlock(id: newBlockId(), depth: 0, text: 'Morning practice 🧘 é'),
        PageBlock(id: newBlockId(), depth: 1, text: '[[Mountain pose]]'),
        PageBlock(id: newBlockId(), depth: 1, text: 'Tree pose, both sides'),
      ],
    );
    vault.dispose();
    print('Created, written and closed.');

    try {
      await Vault.open(path: path, password: 'wrong password');
      print('PROBLEM: a wrong password opened it');
      exitCode = 1;
    } catch (error) {
      print('Wrong password refused: $error');
    }

    vault = await Vault.open(path: path, password: 'correct horse');
    print('Opened again:');
    for (final block in await vault.loadPage(name: '2026-12-29')) {
      print('${'  ' * block.depth}- ${block.text}   (${block.id})');
    }
    vault.dispose();

    final file = latin1.decode(await File(path).readAsBytes());
    final readable =
        file.contains('Tree pose') || file.startsWith('SQLite format 3');
    print(
      readable ? 'PROBLEM: the file is readable' : 'The file is encrypted.',
    );
    if (readable) exitCode = 1;
  } finally {
    await folder.delete(recursive: true);
    RustLib.dispose();
  }
}
