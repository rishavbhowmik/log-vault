// A mouse wheel turns in notches, and each is one big step. Here it becomes a
// glide: the app gets a little of the step in every frame. That happens before
// any widget sees it, so everything that scrolls is smooth.
import 'package:flutter/gestures.dart';
import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'spring.dart';

/// Flutter's own binding, with a smooth mouse wheel.
class AppBinding extends WidgetsFlutterBinding with SmoothWheel {}

mixin SmoothWheel on GestureBinding, SchedulerBinding {
  final _across = Glide(), _down = Glide();
  late final _ticker = Ticker(_frame);

  /// When the last frame was, in seconds since the glide began.
  double _now = 0;

  /// The last notch. What was under the mouse then is what scrolls.
  PointerScrollEvent? _notch;

  @override
  void handlePointerEvent(PointerEvent event) {
    if (event is PointerScrollEvent &&
        event.kind == PointerDeviceKind.mouse &&
        !platformDispatcher.accessibilityFeatures.disableAnimations) {
      _notch = event;
      _across.add(event.scrollDelta.dx, _now);
      _down.add(event.scrollDelta.dy, _now);
      if (!_ticker.isActive) _ticker.start();
      return;
    }
    // A click, or fingers on the trackpad, end it.
    if (event is PointerDownEvent || event is PointerPanZoomStartEvent) _stop();
    super.handlePointerEvent(event);
  }

  void _stop() {
    _ticker.stop();
    _across.stop();
    _down.stop();
    _now = 0;
  }

  void _frame(Duration elapsed) {
    _now = elapsed.inMicroseconds / Duration.microsecondsPerSecond;
    final step = Offset(_across.step(_now), _down.step(_now));
    final notch = _notch!;
    if (_across.left == 0 && _down.left == 0) _stop();
    if (step == Offset.zero) return;
    super.handlePointerEvent(
      PointerScrollEvent(
        viewId: notch.viewId,
        timeStamp: notch.timeStamp + elapsed,
        kind: notch.kind,
        device: notch.device,
        position: notch.position,
        scrollDelta: step,
        embedderId: notch.embedderId,
      ),
    );
  }
}

/// Spreads steps over time. A new one joins those still to come, and goes on
/// at their speed.
class Glide {
  /// More is faster. With 400, most of a step is done in a fifth of a second.
  static const stiffness = 400.0;

  /// What is still to come.
  double left = 0;

  /// From `left` to 0, since `_from`.
  SpringSimulation? _spring;
  double _from = 0;

  void add(double step, double now) {
    if (step == 0) return;
    // Turned back: what is left of the other way is dropped.
    final on = left * step > 0;
    final speed = on ? _spring!.dx(now - _from) : 0.0;
    left = on ? left + step : step;
    _spring = springTo(0, from: left, speed: speed, stiffness: stiffness);
    _from = now;
  }

  /// What comes now.
  double step(double now) {
    final before = left;
    left = _spring?.x(now - _from) ?? 0;
    return before - left;
  }

  void stop() {
    left = 0;
    _spring = null;
  }
}
