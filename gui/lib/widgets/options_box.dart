// The box with the settings.
import 'package:flutter/material.dart';

import '../state/options.dart';

/// The colours to choose from. The first is the app's own.
const accents = {
  'Teal': '#009688',
  'Blue': '#2196F3',
  'Purple': '#673AB7',
  'Pink': '#E91E63',
  'Orange': '#FF9800',
  'Green': '#4CAF50',
};

/// The colour of `#RRGGBB`.
Color colorOf(String accent) =>
    Color(0xFF000000 | int.parse(accent.substring(1), radix: 16));

/// Shows the settings. A change works at once. `tell` gets why one could not
/// be written.
Future<void> showOptions(
  BuildContext context,
  void Function(String problem) tell,
) => showDialog<void>(
  context: context,
  builder: (context) => OptionsBox(tell: tell),
);

class OptionsBox extends StatelessWidget {
  const OptionsBox({super.key, required this.tell});

  final void Function(String problem) tell;

  Future<void> written(Future<void> writing) async {
    try {
      await writing;
    } catch (problem) {
      tell('$problem');
    }
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: options,
    builder: (context, now, _) => AlertDialog(
      title: const Text('Options'),
      content: SizedBox(
        width: 460,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            SwitchListTile(
              autofocus: true,
              title: const Text('Task tracking'),
              subtitle: const Text('The tasks on the right, and the task key'),
              value: now.tasks,
              onChanged: (on) => written(setTasks(on)),
            ),
            SwitchListTile(
              title: const Text('Click asks to open'),
              subtitle: const Text(
                'A click on a link shows the links of the block',
              ),
              value: now.clickAsks,
              onChanged: (on) => written(setClickAsks(on)),
            ),
            ListTile(
              title: const Text('Colour'),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final MapEntry(key: name, value: accent)
                      in accents.entries)
                    IconButton(
                      tooltip: name,
                      icon: Icon(
                        accent == (now.accent ?? accents.values.first)
                            ? Icons.check_circle
                            : Icons.circle,
                        color: colorOf(accent),
                      ),
                      onPressed: () => written(setAccent(accent)),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Close'),
        ),
      ],
    ),
  );
}
