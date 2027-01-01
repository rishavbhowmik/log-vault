// Starts the app.
import 'package:flutter/material.dart';

import 'desktop/home.dart';
import 'desktop/title_strip.dart';
import 'platform/library.dart';
import 'src/rust/api.dart';
import 'src/rust/frb_generated.dart';
import 'state/options.dart';
import 'widgets/options_box.dart';
import 'widgets/smooth_wheel.dart';
import 'widgets/unlock.dart';

/// The same database as the terminal app's. Only one of them can have it open.
final databasePath = defaultDatabase();

Future<void> main() async {
  AppBinding();
  await RustLib.init(externalLibrary: openLibrary());
  runApp(const TrialApp());
}

class TrialApp extends StatefulWidget {
  const TrialApp({super.key});

  @override
  State<TrialApp> createState() => _TrialAppState();
}

class _TrialAppState extends State<TrialApp> {
  Vault? vault;

  /// What to say when the graph is on screen.
  String? notice;

  void open(Vault opened, String? notice) => setState(() {
    vault = opened;
    this.notice = notice;
  });

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: options,
    builder: (context, options, _) => MaterialApp(
      title: 'log-vault',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(
          seedColor: colorOf(options.accent ?? accents.values.first),
          brightness: Brightness.dark,
        ),
      ),
      // Journal text must not reach the system's clipboard.
      builder: (context, child) => Actions(
        actions: {
          CopySelectionTextIntent: CallbackAction<CopySelectionTextIntent>(
            onInvoke: (_) => null,
          ),
        },
        child: child!,
      ),
      home: switch (vault) {
        null => UnlockScreen(
          path: databasePath,
          top: const TitleStrip(),
          onOpen: (opened) => open(opened, options.warning),
        ),
        final vault => HomeScreen(
          // Another graph is another screen: nothing of the old one stays.
          key: ObjectKey(vault),
          vault: vault,
          notice: notice,
          onGraph: open,
        ),
      },
    ),
  );
}
