// The bare minimum: open an encrypted database, write on today's page.
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated_io.dart'
    show ExternalLibrary;

import 'home.dart';
import 'src/rust/api.dart';
import 'src/rust/frb_generated.dart';

/// A copy of the database, beside the real one. Never the real one itself.
final databasePath = () {
  final env = Platform.environment;
  final data = env['XDG_DATA_HOME'] ?? '${env['HOME']}/.local/share';
  return '$data/log-vault/gui-trial.db';
}();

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
  final bool exists = File(databasePath).existsSync();
  String? error;
  bool busy = false;

  @override
  void dispose() {
    password.dispose();
    focus.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    if (busy) return;
    if (!exists && password.text.length < 8) {
      setState(() => error = 'The password needs 8 or more characters');
      focus.requestFocus();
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
      body: Center(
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
              Text(databasePath, style: Theme.of(context).textTheme.bodySmall),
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
              const SizedBox(height: 16),
              FilledButton(
                onPressed: busy ? null : submit,
                child: Text(busy ? 'Working…' : (exists ? 'Open' : 'Create')),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
