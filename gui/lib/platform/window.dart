// The window itself, where the app draws its own title bar
// (MainFlutterWindow.swift).
import 'package:flutter/services.dart';

const _channel = MethodChannel('log-vault/window');

/// Moves the window with the mouse button that is down.
void dragWindow() => _channel.invokeMethod<void>('drag');

/// Asks for an export of Logseq. Null if none was chosen.
Future<String?> chooseExport() => _channel.invokeMethod<String>('chooseExport');

/// What the system does on a double click on a title bar.
void doubleClickTitle() => _channel.invokeMethod<void>('doubleClick');
