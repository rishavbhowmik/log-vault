// What is listed beside the pages: tasks, and what was used last.
import 'package:flutter/foundation.dart';

import '../src/rust/api.dart';
import 'docs.dart';

class ShortLists extends ChangeNotifier {
  ShortLists(this.docs);

  static const recentPages = 10;
  static const recentFiles = 5;

  final Docs docs;

  List<String> recent = [];

  /// The files added last.
  List<StoredFile> added = [];
  List<TaskState> tasks = [];
  int _reading = 0;
  bool _stopped = false;

  Future<void> read() async {
    final mine = ++_reading;
    // Stopped, or read again meanwhile.
    bool old() => _stopped || mine != _reading;
    if (old()) return;
    final names = await docs.vault.recentPages(limit: recentPages);
    if (old()) return;
    final files = await docs.vault.files();
    if (old()) return;
    final states = await docs.vault.tasks();
    if (old()) return;
    docs.recent = names;
    recent = names;
    added = files.take(recentFiles).toList();
    tasks = states;
    notifyListeners();
  }

  /// Reads no more: the database is about to be closed.
  void stop() => _stopped = true;

  @override
  void dispose() {
    stop();
    super.dispose();
  }
}
