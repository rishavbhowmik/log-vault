// Motion that comes to rest by itself: a spring, and a view that gives a
// little when it is pulled past its end.
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:flutter/widgets.dart';

/// From one place to another as fast as it can without swinging past it. More
/// `stiffness` is faster. `speed` is the one it starts with, in pixels a
/// second.
SpringSimulation springTo(
  double to, {
  required double from,
  required double speed,
  required double stiffness,
}) => SpringSimulation(
  SpringDescription.withDampingRatio(mass: 1, stiffness: stiffness),
  from,
  to,
  speed,
  tolerance: const Tolerance(distance: 0.5, velocity: 10),
  snapToEnd: true,
);

/// How far a view is stretched past its end, or before its start if it is less
/// than 0. The further it is pulled, the less it gives. Let go, it springs
/// back.
class Stretch {
  Stretch(TickerProvider vsync, {required this.limit})
    : shown = AnimationController.unbounded(vsync: vsync);

  /// How much of a pull shows at first.
  static const give = 0.55;
  static const stiffness = 250.0;

  /// The pixels that no pull gets past. 0 if nothing may move.
  final double Function() limit;

  /// The pixels on screen.
  final AnimationController shown;

  /// How far the fingers have pulled it.
  double _pulled = 0;

  /// Whether fingers hold it stretched.
  bool get held => _pulled != 0;

  void dispose() => shown.dispose();

  /// A new gesture holds nothing yet. What still springs back goes on.
  void begin() => _pulled = 0;

  /// The first pull, on from what is on screen.
  void start(double move) {
    final (limit, now) = (this.limit(), shown.value.abs());
    final pulled = now == 0
        ? 0.0
        : limit * now / math.max(limit - now, limit / 100) / give;
    _show(shown.value.sign * pulled + move);
  }

  /// Pulls on what is held. Back at rest, it gives what is left of `move`.
  double pull(double move) {
    final next = _pulled + move;
    final back = next * _pulled <= 0;
    _show(back ? 0 : next);
    return back ? next : 0;
  }

  void _show(double pulled) {
    _pulled = pulled;
    final (limit, easy) = (this.limit(), give * pulled.abs());
    shown.value = easy == 0 ? 0 : pulled.sign * limit * easy / (limit + easy);
  }

  /// Lets go: back to rest, first on with the `speed` of the gesture.
  void release(double speed) {
    _pulled = 0;
    final limit = this.limit();
    if (limit == 0) return;
    final free = math.max(0.0, 1 - shown.value.abs() / limit);
    // Any faster and it would pass the limit.
    final fastest = math.sqrt(stiffness) * math.e * limit * free;
    shown.animateWith(
      springTo(
        0,
        from: shown.value,
        speed: (speed * give * free * free).clamp(-fastest, fastest),
        stiffness: stiffness,
      ),
    );
  }
}

/// Draws its child stretched. What it leaves free is empty.
class Stretched extends StatelessWidget {
  const Stretched({super.key, required this.stretch, required this.child});

  final Stretch stretch;
  final Widget child;

  @override
  Widget build(BuildContext context) => ClipRect(
    child: AnimatedBuilder(
      animation: stretch.shown,
      builder: (context, child) => Transform.translate(
        offset: Offset(0, -stretch.shown.value),
        child: child,
      ),
      child: child,
    ),
  );
}
