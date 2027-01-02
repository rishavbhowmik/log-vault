// Where the Rust library is in the finished app.
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart'
    show ExternalLibrary;

ExternalLibrary openLibrary() {
  final contents = File(Platform.resolvedExecutable).parent.parent.path;
  return ExternalLibrary.open('$contents/Frameworks/liblv_bridge.dylib');
}
