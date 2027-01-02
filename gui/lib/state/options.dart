// The settings of the window. They are in `gui.toml`; see `api.rs`.
import 'package:flutter/foundation.dart';

import '../src/rust/api.dart';

/// The settings now. A change works at once, also if it can't be written.
final options = ValueNotifier(readOptions());

Future<void> setTasks(bool on) {
  _set(tasks: on);
  return writeTasks(on_: on);
}

Future<void> setClickAsks(bool on) {
  _set(clickAsks: on);
  return writeClickAsks(on_: on);
}

/// `accent` is `#RRGGBB`.
Future<void> setAccent(String accent) {
  _set(accent: accent);
  return writeAccent(accent: accent);
}

void _set({bool? tasks, bool? clickAsks, String? accent}) {
  final now = options.value;
  options.value = Options(
    tasks: tasks ?? now.tasks,
    clickAsks: clickAsks ?? now.clickAsks,
    accent: accent ?? now.accent,
  );
}
