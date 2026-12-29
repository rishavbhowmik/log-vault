// Starts the app.
import 'package:flutter/material.dart';

import 'desktop/home.dart';
import 'desktop/title_strip.dart';
import 'platform/library.dart';
import 'src/rust/api.dart';
import 'src/rust/frb_generated.dart';
import 'widgets/unlock.dart';

/// The same database as the terminal app's. Only one of them can have it open.
final databasePath = defaultDatabase();

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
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

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'log-vault',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(
          seedColor: Colors.teal,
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
          onOpen: (opened) => setState(() => vault = opened),
        ),
        final vault => HomeScreen(vault: vault),
      },
    );
  }
}
