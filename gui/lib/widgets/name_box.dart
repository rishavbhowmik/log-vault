// The box that asks for a name: of a page, or of a graph.
import 'package:flutter/material.dart';

/// Asks for a name and gives it to `run`, with the box still open. It closes
/// when `run` says true, and shows what `run` throws.
Future<void> askName(
  BuildContext context, {
  required String title,
  required String action,
  required Future<bool> Function(String name) run,
  String name = '',
  String? note,
}) => showDialog<void>(
  context: context,
  barrierDismissible: false,
  builder: (context) =>
      NameBox(title: title, action: action, run: run, name: name, note: note),
);

class NameBox extends StatefulWidget {
  const NameBox({
    super.key,
    required this.title,
    required this.action,
    required this.run,
    required this.name,
    this.note,
  });

  final String title;

  /// What the button says.
  final String action;
  final Future<bool> Function(String name) run;

  /// The name in the field at first.
  final String name;
  final String? note;

  @override
  State<NameBox> createState() => _NameBoxState();
}

class _NameBoxState extends State<NameBox> {
  late final input = TextEditingController(
    text: widget.name,
  )..selection = TextSelection(baseOffset: 0, extentOffset: widget.name.length);
  final focus = FocusNode();
  String? problem;
  bool busy = false;

  @override
  void dispose() {
    input.dispose();
    focus.dispose();
    super.dispose();
  }

  Future<void> done() async {
    if (busy) return;
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      if (await widget.run(input.text)) {
        if (mounted) Navigator.of(context).pop();
        return;
      }
    } catch (error) {
      problem = '$error';
    }
    if (!mounted) return;
    setState(() => busy = false);
    focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !busy,
    child: AlertDialog(
      title: Text(widget.title),
      content: SizedBox(
        width: 420,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            TextField(
              controller: input,
              focusNode: focus,
              autofocus: true,
              autocorrect: false,
              enableSuggestions: false,
              contextMenuBuilder: null,
              onSubmitted: (_) => done(),
              decoration: InputDecoration(errorText: problem, errorMaxLines: 6),
            ),
            if (widget.note case final note?)
              Padding(
                padding: const EdgeInsets.only(top: 16),
                child: Text(note, style: Theme.of(context).textTheme.bodySmall),
              ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: busy ? null : () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: busy ? null : done,
          child: Text(busy ? 'Working…' : widget.action),
        ),
      ],
    ),
  );
}
