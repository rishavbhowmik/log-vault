// Opens or creates the encrypted database.
import 'dart:io';

import 'package:flutter/material.dart';

import '../src/rust/api.dart';

class UnlockScreen extends StatefulWidget {
  const UnlockScreen({
    super.key,
    required this.path,
    required this.onOpen,
    this.top,
  });

  /// Where the database is, or will be.
  final String path;

  final void Function(Vault) onOpen;

  /// Drawn at the top of the screen.
  final Widget? top;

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
  late final bool exists = File(widget.path).existsSync();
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
          ? await Vault.open(path: widget.path, password: password.text)
          : await Vault.create(
              path: widget.path,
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
          ?widget.top,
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
                    widget.path,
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
