// The main key for shortcuts: Cmd on a Mac.
import 'package:flutter/services.dart';

bool get commandPressed => HardwareKeyboard.instance.isMetaPressed;

/// How it is written in a hint.
const commandSign = '⌘';
