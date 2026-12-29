// Files dragged over the window from another program
// (MainFlutterWindow.swift).
import 'package:flutter/services.dart';

const _channel = MethodChannel('log-vault/drops');

typedef DroppedFile = ({String path, String name});

/// Tells where files are over the window, from its top left, that they left
/// it, and that they were let go. Until [stopDrops].
void listenForDrops({
  required void Function(Offset at) over,
  required void Function() out,
  required void Function(Offset at, List<DroppedFile> files) drop,
}) => _channel.setMethodCallHandler((call) async {
  switch (call.method) {
    case 'over':
      over(_place(call.arguments));
    case 'out':
      out();
    case 'drop':
      final given = call.arguments as Map;
      drop(_place(given['at']), [
        for (final [String path, String name] in given['files'] as List)
          (path: path, name: name),
      ]);
  }
});

void stopDrops() => _channel.setMethodCallHandler(null);

Offset _place(Object? at) {
  final [x as num, y as num] = at as List;
  return Offset(x.toDouble(), y.toDouble());
}
