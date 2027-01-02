// Pictures of the screen, taken in any program with Ctrl+Shift+3 and
// Ctrl+Shift+4 (Screenshots.swift). In memory only.
import 'package:flutter/services.dart';

const _channel = MethodChannel('log-vault/screenshots');

/// Takes the shortcuts, until [stopScreenshots]. A picture comes as a PNG,
/// with the time the keys were pressed.
Future<void> listenForScreenshots({
  required void Function(Uint8List png, DateTime at) taken,
  required void Function(String why) failed,
}) async {
  _channel.setMethodCallHandler((call) async {
    switch (call.method) {
      case 'taken':
        final given = call.arguments as Map;
        taken(
          given['png'] as Uint8List,
          DateTime.fromMillisecondsSinceEpoch(given['at'] as int),
        );
      case 'failed':
        failed(call.arguments as String);
    }
  });
  if (await _channel.invokeMethod<bool>('listen') == false) {
    failed("macOS didn't give log-vault the keys ⌃⇧3 and ⌃⇧4");
  }
}

/// Done when the pictures that were taken before have come.
Future<void> stopScreenshots() => _channel.invokeMethod<void>('stop');
