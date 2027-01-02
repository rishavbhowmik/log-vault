// The journal: one day fills the window, and scrolling past its end goes to
// the next one. Down is back in time.
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';

import '../state/days.dart';
import '../state/docs.dart';
import '../state/navigation.dart' show JournalView;
import '../state/page_doc.dart';
import 'page_pane.dart';
import 'spring.dart';
import 'wheel.dart';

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
    with TickerProviderStateMixin
    implements JournalView {
  /// How far a day must be pulled, as a part of the window, to let it go.
  static const pull = 0.18;

  /// Pixels a second that let it go however short the pull.
  static const flick = 350.0;

  /// Of the slide from day to day.
  static const stiffness = 800.0;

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

  /// At the ends of a day, where it goes no further, it gives a little.
  late final stretch = Stretch(
    this,
    limit: () => MediaQuery.disableAnimationsOf(context) ? 0 : view / 8,
  );
  final wheel = Wheel();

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

  @override
  void dispose() {
    motion.dispose();
    stretch.dispose();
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
          springTo(
            to,
            from: from,
            speed: speed.clamp(-most, most),
            stiffness: stiffness,
          ),
        )
        // Not when a new gesture stops it.
        .then((_) => arrive(day));
  }

  void arrive(int day) {
    if (!mounted) return;
    moveTo(day * view);
    wheel.arrived();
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

  bool isDay(int day) => day >= top && day < room + journalDays;

  /// A day that was still rolling ran into its end.
  bool ranOut(OverscrollNotification end) {
    if (end.depth == 0 && end.velocity != 0) stretch.release(end.velocity);
    return false;
  }

  // ---- Trackpad and touch: the day follows the fingers ----

  void start(DragStartDetails details) {
    motion.stop();
    _then = null;
    base = pages.page!.round();
    began = details;
    scrolled = 0;
    stretch.begin();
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
    if (stretch.held) move = stretch.pull(move);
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
    final rest = move - own;
    if (rest == 0) return;
    innerDrag?.cancel();
    // A swipe that scrolled the day to its end does not go on to the next one.
    if (scrolled > kTouchSlop || !isDay(base + rest.sign.toInt())) {
      stretch.start(rest);
    } else {
      moveTo(base * view + within(rest));
    }
  }

  /// One gesture goes one day at most.
  double within(double off) => off.clamp(-view, view);

  void end(DragEndDetails details) {
    final speed = -(details.primaryVelocity ?? 0);
    final off = pages.position.pixels - base * view;
    if (stretch.held) stretch.release(speed);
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
    if (stretch.held) stretch.release(0);
    if (pages.position.pixels != settled * view) slide(base, 0);
  }

  // ---- Mouse wheel: past the end it turns one day at a time ----

  void signal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent) return;
    GestureBinding.instance.pointerSignalResolver.register(event, (event) {
      final move = (event as PointerScrollEvent).scrollDelta.dy;
      if (motion.isAnimating || move == 0) return;
      if (left(settled, move) > 0) {
        inner[settled]!.position.pointerScroll(move);
        return wheel.scrolled();
      }
      final way = wheel.turn(move);
      if (way != 0 && isDay(settled + way)) slide(settled + way, 0);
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
        child: Stretched(
          stretch: stretch,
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
  Widget build(BuildContext context) => NotificationListener(
    onNotification: widget.journal.ranOut,
    child: PagePane(
      title: MaterialLocalizations.of(context).formatFullDate(date),
      doc: doc,
      scroll: scroll,
      physics: const HeldScrollPhysics(),
    ),
  );
}
