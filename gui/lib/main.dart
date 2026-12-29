// Starts the app: opens or creates the encrypted database.
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart'
    show ExternalLibrary;

import 'home.dart';
import 'src/rust/api.dart';
import 'src/rust/frb_generated.dart';
import 'title_strip.dart';

/// The same database as the terminal app's. Only one of them can have it open.
final databasePath = defaultDatabase();

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final contents = File(Platform.resolvedExecutable).parent.parent.path;
  await RustLib.init(
    externalLibrary: ExternalLibrary.open(
      '$contents/Frameworks/liblv_bridge.dylib',
    ),
  );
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
          onOpen: (opened) => setState(() => vault = opened),
        ),
        final vault => HomeScreen(vault: vault),
      },
    );
  }
}

class UnlockScreen extends StatefulWidget {
  const UnlockScreen({super.key, required this.onOpen});

  final void Function(Vault) onOpen;

  @override
  State<UnlockScreen> createState() => _UnlockScreenState();
}

class _UnlockScreenState extends State<UnlockScreen> {
  final password = TextEditingController();
  final focus = FocusNode();

  /// The same again, for a new database: a slip would lock you out.
  final again = TextEditingController();
  final againFocus = FocusNode();
  String? againError;
  final bool exists = File(databasePath).existsSync();
  String? error;
  bool busy = false;

  @override
  void dispose() {
    password.dispose();
    focus.dispose();
    again.dispose();
    againFocus.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    if (busy) return;
    setState(() => error = againError = null);
    if (!exists && password.text.runes.length < 8) {
      setState(() => error = 'The password needs 8 or more characters');
      focus.requestFocus();
      return;
    }
    if (!exists && again.text != password.text) {
      // Nothing typed there yet: only go on to it.
      if (again.text.isNotEmpty) {
        setState(() => againError = "Passwords don't match");
      }
      again.clear();
      againFocus.requestFocus();
      return;
    }
    setState(() => busy = true);
    try {
      final vault = exists
          ? await Vault.open(path: databasePath, password: password.text)
          : await Vault.create(
              path: databasePath,
              password: password.text,
              graph: 'Personal',
            );
      widget.onOpen(vault);
    } catch (problem) {
      if (!mounted) return;
      password.clear();
      again.clear();
      setState(() {
        busy = false;
        error = '$problem';
      });
      focus.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Stack(
        children: [
          const TitleStrip(),
          Center(
            child: SizedBox(
              width: 420,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    exists ? 'Open database' : 'Create database',
                    style: Theme.of(context).textTheme.headlineSmall,
                  ),
                  const SizedBox(height: 8),
                  Text(
                    databasePath,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 16),
                  TextField(
                    controller: password,
                    focusNode: focus,
                    autofocus: true,
                    obscureText: true,
                    onSubmitted: (_) => submit(),
                    decoration: InputDecoration(
                      labelText: 'Password',
                      errorText: error,
                      border: const OutlineInputBorder(),
                    ),
                  ),
                  if (!exists) ...[
                    const SizedBox(height: 16),
                    TextField(
                      controller: again,
                      focusNode: againFocus,
                      obscureText: true,
                      onSubmitted: (_) => submit(),
                      decoration: InputDecoration(
                        labelText: 'The same password again',
                        errorText: againError,
                        border: const OutlineInputBorder(),
                      ),
                    ),
                  ],
                  const SizedBox(height: 16),
                  FilledButton(
                    onPressed: busy ? null : submit,
                    child: Text(
                      busy ? 'Working…' : (exists ? 'Open' : 'Create'),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
