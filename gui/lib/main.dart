// SPDX-License-Identifier: GPL-3.0-or-later
//! Pocketdroid desktop app entry point.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'app_controller.dart';
import 'app_shell.dart';
import 'desktop.dart';
import 'pocketdroid_cli.dart';
import 'prefs.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  final service = PocketdroidCli();
  final prefsStore = AppPrefsStore.defaultStore();
  runApp(
    PocketdroidApp(
      service: service,
      prefsStore: prefsStore,
      desktop: DesktopIntegration(),
    ),
  );
}

class PocketdroidApp extends StatefulWidget {
  const PocketdroidApp({
    super.key,
    required this.service,
    required this.prefsStore,
    this.initialPrefs,
    this.desktop,
  });

  final PocketdroidService service;
  final AppPrefsStore prefsStore;
  final AppPrefs? initialPrefs;
  final DesktopIntegration? desktop;

  @override
  State<PocketdroidApp> createState() => _PocketdroidAppState();
}

class _PocketdroidAppState extends State<PocketdroidApp> {
  late final AppController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AppController(
      service: widget.service,
      prefsStore: widget.prefsStore,
      initialPrefs: widget.initialPrefs ?? const AppPrefs(),
      onNotify: widget.desktop?.notify,
    );
    _controller.initialize();
    final desktop = widget.desktop;
    if (desktop != null) unawaited(desktop.start());
  }

  @override
  void dispose() {
    final desktop = widget.desktop;
    if (desktop != null) unawaited(desktop.dispose());
    _controller.dispose();
    super.dispose();
  }

  ThemeData _theme(Brightness brightness) {
    final scheme = ColorScheme.fromSeed(
      seedColor: const Color(0xFF00796B),
      brightness: brightness,
    );
    return ThemeData(
      useMaterial3: true,
      colorScheme: scheme,
      cardTheme: CardThemeData(
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(16),
          side: BorderSide(color: scheme.outlineVariant),
        ),
      ),
      inputDecorationTheme: const InputDecorationTheme(
        border: OutlineInputBorder(),
      ),
    );
  }

  ThemeMode _themeMode(AppPrefs prefs) {
    switch (prefs.theme) {
      case AppThemeChoice.system:
        return ThemeMode.system;
      case AppThemeChoice.light:
        return ThemeMode.light;
      case AppThemeChoice.dark:
        return ThemeMode.dark;
    }
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: _controller,
      builder: (context, _) {
        final prefs = _controller.prefs;
        return MaterialApp(
          title: 'Pocketdroid',
          debugShowCheckedModeBanner: false,
          theme: _theme(Brightness.light),
          darkTheme: _theme(Brightness.dark),
          themeMode: _themeMode(prefs),
          builder: (context, child) {
            final media = MediaQuery.of(context);
            final base = media.textScaler;
            return MediaQuery(
              data: media.copyWith(
                textScaler: prefs.largeText
                    ? TextScaler.linear(base.scale(1.0) * 1.25)
                    : base,
              ),
              child: child ?? const SizedBox.shrink(),
            );
          },
          home: AppShell(controller: _controller),
        );
      },
    );
  }
}
