// The top of the window. There is no title bar: the app draws up to the edge,
// and macOS puts only the red, yellow and green buttons over it.
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../platform/window.dart';

/// Moves the window when it is dragged, as a title bar does.
class TitleStrip extends StatelessWidget {
  const TitleStrip({super.key, this.height = high, this.child});

  /// As high as the bar macOS would draw, so the three buttons are in its
  /// middle.
  static const high = 52.0;

  /// The room at the left for the three buttons.
  static const buttons = 92.0;

  /// With `child` beside the three buttons.
  static Widget beside(Widget child) => TitleStrip(
    child: Row(
      children: [
        const SizedBox(width: buttons),
        Expanded(child: child),
      ],
    ),
  );

  final double height;
  final Widget? child;

  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    dragStartBehavior: DragStartBehavior.down,
    onPanStart: (_) => dragWindow(),
    // Not `onDoubleTap`: every button here would wait for a second click.
    onTapUp: (_) => _tapped(),
    child: SizedBox(height: height, child: child),
  );

  static DateTime _last = DateTime(0);

  static void _tapped() {
    final now = DateTime.now();
    final twice = now.difference(_last) < kDoubleTapTimeout;
    _last = twice ? DateTime(0) : now;
    if (twice) doubleClickTitle();
  }
}

/// A small button in the strip.
class StripButton extends StatelessWidget {
  const StripButton(this.icon, this.tooltip, this.onPressed, {super.key});

  final IconData icon;
  final String tooltip;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) => IconButton(
    icon: Icon(icon),
    iconSize: 18,
    tooltip: tooltip,
    padding: EdgeInsets.zero,
    constraints: const BoxConstraints.tightFor(width: 34, height: 30),
    style: IconButton.styleFrom(
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
    ),
    onPressed: onPressed,
  );
}
