// The journal: one day fills the window, and scrolling past its end goes to
// the next one. Down is back in time.
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/physics.dart';
import 'package:flutter/rendering.dart';

import '../state/days.dart';
import '../state/docs.dart';
import '../state/navigation.dart' show JournalView;
import '../state/page_doc.dart';
import 'page_pane.dart';

class Journal extends StatefulWidget {
  const Journal({
    super.key,
    required this.docs,
    required this.today,
    required this.day,
  });

  final Docs docs;
  final DateTime today;

  /// How many days ago the day at rest on screen is. Kept up to date here.
  final ValueNotifier<int> day;

  @override
  State<Journal> createState() => JournalState();
}

class JournalState extends State<Journal>
    with SingleTickerProviderStateMixin
    implements JournalView {
  /// How far a day must be pulled, as a part of the window, to let it go.
  static const pull = 0.18;

  /// Pixels a second that let it go however short the pull.
  static const flick = 350.0;

  /// How much turning of a mouse wheel goes to the next day.
  static const wheelTurn = 60.0;
  static const wheelRest = Duration(milliseconds: 200);

  static const stiffness = 800.0;

  /// Comes to rest as fast as it can without swinging past the day.
  static final spring = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: stiffness,
  );

  /// Room for the days to come while the app is open. Days are counted here
  /// from the one that is `room` days after `first`, back in time: so a new day
  /// moves none of the others.
  static const room = 3650;

  late final DateTime first = widget.today;

  /// Where today is: the first day that can be shown.
  int get top => room - daysBetween(first, widget.today);

  final pages = PageController(initialPage: room);
  late final AnimationController motion = AnimationController.unbounded(
    vsync: this,
  )..addListener(() => moveTo(motion.value));

  /// The scrolling within each day that is built.
  final inner = <int, ScrollController>{};

  /// The day at rest on screen. It and its neighbours have their text.
  int settled = room;

  /// The page of the day at rest.
  @override
  String get name => dayName(dateOf(settled));

  DateTime dateOf(int day) =>
      DateTime(first.year, first.month, first.day + room - day);

  /// What to do once the day that was asked for is there.
  VoidCallback? _then;

  /// The day a gesture began on.
  int base = 0;
  Drag? innerDrag;
  DragStartDetails? began;

  /// How far the gesture has scrolled within the day.
  double scrolled = 0;

  double wheel = 0;
  DateTime wheelBusy = DateTime(0);

  @override
  void dispose() {
    motion.dispose();
    pages.dispose();
    super.dispose();
  }

  double get view => pages.position.viewportDimension;

  void moveTo(double pixels) => pages.position.jumpTo(
    pixels.clamp(top * view, pages.position.maxScrollExtent),
  );

  /// Goes to a day: a neighbour slides in, any other is just there.
  @override
  void show(int ago, {bool slowly = true, VoidCallback? then}) {
    final day = top + ago;
    motion.stop();
    _then = then;
    if (slowly && (day - settled).abs() == 1) {
      slide(day, 0);
    } else if (day != settled || pages.position.pixels != day * view) {
      arrive(day);
    } else {
      _arrived();
    }
  }

  void _arrived() {
    final then = _then;
    _then = null;
    if (then != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => then());
      WidgetsBinding.instance.scheduleFrame();
    }
  }

  /// `speed` is that of the gesture, so the motion goes on from it.
  void slide(int day, double speed) {
    final from = pages.position.pixels;
    final to = day * view;
    if (MediaQuery.disableAnimationsOf(context) || from == to) {
      return arrive(day);
    }
    // Any faster and it would swing past.
    final most = math.sqrt(stiffness) * (to - from).abs();
    motion
        .animateWith(
          SpringSimulation(
            spring,
            from,
            to,
            speed.clamp(-most, most),
            tolerance: const Tolerance(distance: 0.5, velocity: 10),
            snapToEnd: true,
          ),
        )
        // Not when a new gesture stops it.
        .then((_) => arrive(day));
  }

  void arrive(int day) {
    if (!mounted) return;
    moveTo(day * view);
    wheelBusy = DateTime.now();
    if (day == settled) return _arrived();
    FocusManager.instance.primaryFocus?.unfocus();
    // Only now, with nothing moving, the next neighbour gets its text.
    setState(() => settled = day);
    widget.day.value = day - top;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      rest(day - 1);
      rest(day + 1);
    });
    _arrived();
  }

  /// Puts a day off screen where you will come into it: a later day at its
  /// end, without the space below it, an earlier one at its start.
  void rest(int day) {
    final scroll = inner[day];
    if (!mounted || scroll == null || !scroll.hasClients) return;
    if (day == settled) return;
    final position = scroll.position;
    final end =
        position.maxScrollExtent -
        PagePane.spaceBelow(position.viewportDimension);
    position.jumpTo(day < settled ? math.max(0, end) : 0);
  }

  /// How far the day can still scroll in the direction of `move`.
  double left(int day, double move) {
    final scroll = inner[day];
    if (scroll == null || !scroll.hasClients) return 0;
    final position = scroll.position;
    return move > 0
        ? math.max(0, position.maxScrollExtent - position.pixels)
        : math.max(0, position.pixels - position.minScrollExtent);
  }

  // ---- Trackpad and touch: the day follows the fingers ----

  void start(DragStartDetails details) {
    motion.stop();
    _then = null;
    base = pages.page!.round();
    began = details;
    scrolled = 0;
  }

  void update(DragUpdateDetails details) {
    var move = -details.primaryDelta!;
    final off = pages.position.pixels - base * view;
    if (off != 0) {
      final next = off + move;
      if (next * off > 0) return moveTo(base * view + within(next));
      // Pulled back to where it was: what is left scrolls the day.
      moveTo(base * view);
      move = next;
    }
    final can = left(base, move);
    final own = move.clamp(-can, can);
    if (own != 0) {
      scrolled += own.abs();
      innerDrag ??= inner[base]!.position.drag(began!, () => innerDrag = null);
      innerDrag?.update(
        DragUpdateDetails(
          globalPosition: details.globalPosition,
          sourceTimeStamp: details.sourceTimeStamp,
          delta: Offset(0, -own),
          primaryDelta: -own,
        ),
      );
    }
    // A swipe that scrolled the day to its end does not go on to the next one.
    if (move - own != 0 && scrolled <= kTouchSlop) {
      innerDrag?.cancel();
      moveTo(base * view + within(move - own));
    }
  }

  /// One gesture goes one day at most.
  double within(double off) => off.clamp(-view, view);

  void end(DragEndDetails details) {
    final speed = -(details.primaryVelocity ?? 0);
    final off = pages.position.pixels - base * view;
    if (off == 0) {
      innerDrag?.end(details);
      if (base != settled) arrive(base);
      return;
    }
    final along = speed * off.sign;
    final go = along > flick || (off.abs() > pull * view && along > -flick);
    slide(base + (go ? off.sign.toInt() : 0), speed);
  }

  void cancel() {
    innerDrag?.cancel();
    if (pages.position.pixels != settled * view) slide(base, 0);
  }

  // ---- Mouse wheel: past the end it turns one day at a time ----

  void signal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent) return;
    GestureBinding.instance.pointerSignalResolver.register(event, (event) {
      final move = (event as PointerScrollEvent).scrollDelta.dy;
      final now = DateTime.now();
      if (motion.isAnimating || move == 0) return;
      if (left(settled, move) > 0) {
        inner[settled]!.position.pointerScroll(move);
        wheel = 0;
        wheelBusy = now;
        return;
      }
      // The same turn of the wheel that reached the end does not go on.
      if (now.difference(wheelBusy) < wheelRest) {
        wheelBusy = now;
        return;
      }
      wheel = wheel * move < 0 ? move : wheel + move;
      final day = settled + wheel.sign.toInt();
      if (wheel.abs() < wheelTurn || day < top || day >= room + journalDays) {
        return;
      }
      wheel = 0;
      slide(day, 0);
    });
  }

  @override
  Widget build(BuildContext context) {
    return Listener(
      onPointerSignal: signal,
      child: RawGestureDetector(
        behavior: HitTestBehavior.translucent,
        gestures: {
          VerticalDragGestureRecognizer:
              GestureRecognizerFactoryWithHandlers<
                VerticalDragGestureRecognizer
              >(
                // Not the mouse: dragging it selects text.
                () => VerticalDragGestureRecognizer(
                  supportedDevices: const {
                    PointerDeviceKind.trackpad,
                    PointerDeviceKind.touch,
                  },
                ),
                (recognizer) => recognizer
                  ..onStart = start
                  ..onUpdate = update
                  ..onEnd = end
                  ..onCancel = cancel,
              ),
        },
        child: PageView.builder(
          controller: pages,
          scrollDirection: Axis.vertical,
          physics: const NeverScrollableScrollPhysics(),
          // Builds the day before and after, too.
          allowImplicitScrolling: true,
          itemCount: room + journalDays,
          itemBuilder: (context, day) => KeepView(
            child: Day(
              key: ValueKey(day),
              journal: this,
              day: day,
              near: day >= top && (day - settled).abs() <= 1,
            ),
          ),
        ),
      ),
    );
  }
}

/// Bringing the cursor into view ends here: it scrolls the day, and must not
/// move from one day to another.
class KeepView extends SingleChildRenderObjectWidget {
  const KeepView({super.key, super.child});

  @override
  RenderObject createRenderObject(BuildContext context) => RenderKeepView();
}

class RenderKeepView extends RenderProxyBox {
  @override
  void showOnScreen({
    RenderObject? descendant,
    Rect? rect,
    Duration duration = Duration.zero,
    Curve curve = Curves.ease,
  }) {}
}

class Day extends StatefulWidget {
  const Day({
    super.key,
    required this.journal,
    required this.day,
    required this.near,
  });

  final JournalState journal;
  final int day;

  /// On screen or next to it: time to have its text.
  final bool near;

  @override
  State<Day> createState() => _DayState();
}

class _DayState extends State<Day> {
  final scroll = ScrollController();
  PageDoc? doc;

  DateTime get date => widget.journal.dateOf(widget.day);

  @override
  void initState() {
    super.initState();
    widget.journal.inner[widget.day] = scroll;
    if (widget.near) use();
  }

  @override
  void didUpdateWidget(Day old) {
    super.didUpdateWidget(old);
    if (widget.near && doc == null) use();
  }

  void use() {
    final doc = this.doc = widget.journal.widget.docs.use(dayName(date));
    doc.ready.then((_) {
      // Its blocks are laid out in the next frame.
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) widget.journal.rest(widget.day);
      });
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    widget.journal.inner.remove(widget.day);
    if (doc case final doc?) widget.journal.widget.docs.release(doc);
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => PagePane(
    title: MaterialLocalizations.of(context).formatFullDate(date),
    doc: doc,
    scroll: scroll,
    physics: const HeldScrollPhysics(),
  );
}
