// Shows a stored image or PDF over the whole window. The file is only in
// memory, and no longer than it is shown.
import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data' show Float64List;
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'pictures.dart';
import 'src/rust/api.dart';
import 'title_strip.dart';

Future<void> showFile(
  BuildContext context,
  Vault vault,
  String id,
  String name,
) => showDialog<void>(
  context: context,
  animationStyle: AnimationStyle.noAnimation,
  builder: (context) => Viewer(vault: vault, id: id, name: name),
);

/// What the system says about a PDF that is open.
typedef Pdf = ({int id, List<Size> pages});

class Viewer extends StatefulWidget {
  const Viewer({
    super.key,
    required this.vault,
    required this.id,
    required this.name,
  });

  final Vault vault;
  final String id;
  final String name;

  @override
  State<Viewer> createState() => _ViewerState();
}

class _ViewerState extends State<Viewer> {
  /// A larger file is not read.
  static const most = 1000 * 1000 * 1000;

  /// The longer side of an image in memory, in pixels.
  static const longest = 4096;

  static const steps = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];

  final scroll = ScrollController();
  final sideways = ScrollController();
  final moved = TransformationController();
  ImageProvider? image;
  Pdf? pdf;
  String? problem;
  double zoom = 1;

  @override
  void initState() {
    super.initState();
    read();
  }

  Future<void> read() async {
    try {
      final file = await widget.vault.fileContents(id: widget.id, most: most);
      if (!mounted) return;
      if (file == null) {
        setState(() => problem = 'This file is too large to show');
      } else if (isPdf(widget.name)) {
        await openPdf(file);
      } else {
        setState(
          () => image = ResizeImage(
            MemoryImage(file),
            width: longest,
            height: longest,
            policy: ResizeImagePolicy.fit,
          ),
        );
      }
    } catch (error) {
      if (mounted) setState(() => problem = "Can't show this file: $error");
    }
  }

  Future<void> openPdf(Uint8List file) async {
    final found = await pictureChannel.invokeMapMethod<String, Object?>(
      'open',
      {'file': file},
    );
    final id = found?['id'] as int?;
    if (id == null) {
      if (!mounted) return;
      final locked = found?['locked'] == true;
      setState(
        () => problem = locked
            ? 'This PDF has a password of its own'
            : "This PDF can't be read",
      );
      return;
    }
    final sizes = found!['sizes']! as Float64List;
    if (!mounted) return close(id);
    setState(
      () => pdf = (
        id: id,
        pages: [
          for (var i = 0; i + 1 < sizes.length; i += 2)
            Size(math.max(1, sizes[i]), math.max(1, sizes[i + 1])),
        ],
      ),
    );
  }

  static void close(int id) => pictureChannel.invokeMethod('close', {'id': id});

  @override
  void dispose() {
    image?.evict();
    if (pdf case final pdf?) close(pdf.id);
    scroll.dispose();
    sideways.dispose();
    moved.dispose();
    super.dispose();
  }

  void size(int by) {
    final now = steps.indexOf(zoom);
    setZoom(by == 0 ? 1 : steps[(now + by).clamp(0, steps.length - 1)]);
  }

  void setZoom(double next) {
    if (next == zoom) return;
    // The same part of the text stays on top.
    if (scroll.hasClients) scroll.jumpTo(scroll.offset * next / zoom);
    setState(() => zoom = next);
    if (image != null) {
      final window = MediaQuery.sizeOf(context);
      moved.value = Matrix4.identity()
        ..translateByDouble(
          window.width * (1 - next) / 2,
          window.height * (1 - next) / 2,
          0,
          1,
        )
        ..scaleByDouble(next, next, 1, 1);
    }
  }

  void move(double by) {
    if (!scroll.hasClients) return;
    final to = scroll.offset + by;
    scroll.jumpTo(to.clamp(0, scroll.position.maxScrollExtent));
  }

  KeyEventResult onKey(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final cmd = HardwareKeyboard.instance.isMetaPressed;
    final window = MediaQuery.sizeOf(context).height - 80;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.escape:
        Navigator.pop(context);
      case LogicalKeyboardKey.equal || LogicalKeyboardKey.add when cmd:
        size(1);
      case LogicalKeyboardKey.minus when cmd:
        size(-1);
      case LogicalKeyboardKey.digit0 when cmd:
        size(0);
      case LogicalKeyboardKey.arrowDown:
        move(60);
      case LogicalKeyboardKey.arrowUp:
        move(-60);
      case LogicalKeyboardKey.pageDown || LogicalKeyboardKey.space:
        move(window);
      case LogicalKeyboardKey.pageUp:
        move(-window);
      case LogicalKeyboardKey.home:
        move(double.negativeInfinity);
      case LogicalKeyboardKey.end:
        move(double.infinity);
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final pages = pdf?.pages.length;
    return Dialog.fullscreen(
      child: Focus(
        autofocus: true,
        onKeyEvent: onKey,
        child: Column(
          children: [
            TitleStrip(
              child: Row(
                children: [
                  const SizedBox(width: TitleStrip.buttons),
                  Expanded(
                    child: Text(
                      widget.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (pages != null)
                    Text(pages == 1 ? '1 page' : '$pages pages'),
                  const SizedBox(width: 16),
                  button(Icons.remove, 'Smaller  ⌘−', () => size(-1)),
                  button(Icons.add, 'Larger  ⌘+', () => size(1)),
                  button(
                    Icons.close,
                    'Close  Esc',
                    () => Navigator.pop(context),
                  ),
                ],
              ),
            ),
            const Divider(height: 1),
            Expanded(child: contents()),
          ],
        ),
      ),
    );
  }

  Widget button(IconData icon, String text, VoidCallback action) => IconButton(
    icon: Icon(icon),
    tooltip: text,
    // The keys stay with the viewer.
    focusNode: FocusNode(skipTraversal: true, canRequestFocus: false),
    onPressed: action,
  );

  Widget contents() {
    if (problem case final problem?) return Center(child: Text(problem));
    if (image case final image?) {
      return InteractiveViewer(
        transformationController: moved,
        minScale: steps.first,
        maxScale: 8,
        child: SizedBox.expand(
          child: Image(
            image: image,
            fit: BoxFit.scaleDown,
            semanticLabel: widget.name,
            errorBuilder: (_, _, _) =>
                const Center(child: Text("This image can't be read")),
          ),
        ),
      );
    }
    final pdf = this.pdf;
    if (pdf == null) return const Center(child: CircularProgressIndicator());
    return LayoutBuilder(
      builder: (context, room) {
        final width = math.min(room.maxWidth - 32, 900.0) * zoom;
        return SingleChildScrollView(
          controller: sideways,
          scrollDirection: Axis.horizontal,
          child: SizedBox(
            width: math.max(room.maxWidth, width + 32),
            child: ListView.builder(
              controller: scroll,
              itemCount: pdf.pages.length,
              itemBuilder: (context, index) => Center(
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  child: SizedBox(
                    width: width,
                    height: width / pdf.pages[index].aspectRatio,
                    child: PdfPage(
                      key: ValueKey((index, width)),
                      pdf: pdf.id,
                      index: index,
                      width: width,
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

/// One page of a PDF, drawn by the system once it is on screen.
class PdfPage extends StatefulWidget {
  const PdfPage({
    super.key,
    required this.pdf,
    required this.index,
    required this.width,
  });

  final int pdf;
  final int index;
  final double width;

  @override
  State<PdfPage> createState() => _PdfPageState();
}

class _PdfPageState extends State<PdfPage> {
  /// Pages that only fly past are not drawn.
  static const rest = Duration(milliseconds: 60);

  late final Timer soon = Timer(rest, draw);
  ui.Image? page;

  @override
  void initState() {
    super.initState();
    soon.isActive;
  }

  Future<void> draw() async {
    final sharp = MediaQuery.devicePixelRatioOf(context);
    final drawn = await pictureChannel
        .invokeMapMethod<String, Object?>('page', {
          'id': widget.pdf,
          'index': widget.index,
          'width': (widget.width * sharp).round(),
        });
    if (drawn == null || !mounted) return;
    ui.decodeImageFromPixels(
      drawn['pixels']! as Uint8List,
      drawn['width']! as int,
      drawn['height']! as int,
      ui.PixelFormat.bgra8888,
      (image) {
        if (!mounted) return image.dispose();
        setState(() => page = image);
      },
    );
  }

  @override
  void dispose() {
    soon.cancel();
    page?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: Colors.white,
    child: page == null ? null : RawImage(image: page, fit: BoxFit.fill),
  );
}
