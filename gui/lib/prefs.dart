// SPDX-License-Identifier: GPL-3.0-or-later
//! Small GUI preferences (look, simple mode, larger text), stored as JSON.

import 'dart:convert';
import 'dart:io';

enum AppThemeChoice { system, light, dark }

class AppPrefs {
  const AppPrefs({
    this.theme = AppThemeChoice.system,
    this.simpleMode = true,
    this.largeText = false,
  });

  final AppThemeChoice theme;
  final bool simpleMode;
  final bool largeText;

  AppPrefs copyWith({
    AppThemeChoice? theme,
    bool? simpleMode,
    bool? largeText,
  }) {
    return AppPrefs(
      theme: theme ?? this.theme,
      simpleMode: simpleMode ?? this.simpleMode,
      largeText: largeText ?? this.largeText,
    );
  }

  Map<String, dynamic> toJson() => {
    'theme': theme.name,
    'simple_mode': simpleMode,
    'large_text': largeText,
  };

  factory AppPrefs.fromJson(Map<String, dynamic> json) {
    final themeName = json['theme'] as String? ?? 'system';
    return AppPrefs(
      theme: AppThemeChoice.values.firstWhere(
        (v) => v.name == themeName,
        orElse: () => AppThemeChoice.system,
      ),
      simpleMode: json['simple_mode'] as bool? ?? true,
      largeText: json['large_text'] as bool? ?? false,
    );
  }
}

class AppPrefsStore {
  AppPrefsStore(this.file);

  final File file;

  /// Default location next to Pocketdroid's data.
  static AppPrefsStore defaultStore() {
    final override = Platform.environment['POCKETDROID_GUI_PREFS'];
    if (override != null && override.trim().isNotEmpty) {
      return AppPrefsStore(File(override.trim()));
    }
    final env = Platform.environment;
    String dir;
    if (Platform.isWindows) {
      final base = env['LOCALAPPDATA'] ?? env['USERPROFILE'];
      dir = base != null
          ? '$base${Platform.pathSeparator}Pocketdroid'
          : '.pocketdroid';
    } else if (Platform.isMacOS) {
      final home = env['HOME'] ?? '.';
      dir = '$home/Library/Application Support/Pocketdroid';
    } else {
      final xdg = env['XDG_DATA_HOME'];
      final home = env['HOME'];
      if (xdg != null && xdg.isNotEmpty) {
        dir = '$xdg/pocketdroid';
      } else if (home != null) {
        dir = '$home/.local/share/pocketdroid';
      } else {
        dir = '.pocketdroid';
      }
    }
    return AppPrefsStore(
      File('$dir${Platform.pathSeparator}gui_prefs.json'),
    );
  }

  Future<AppPrefs> load() async {
    try {
      if (!file.existsSync()) return const AppPrefs();
      final text = file.readAsStringSync();
      final decoded = jsonDecode(text);
      if (decoded is Map<String, dynamic>) return AppPrefs.fromJson(decoded);
    } catch (_) {
      // A broken preferences file must not stop the app.
    }
    return const AppPrefs();
  }

  Future<void> save(AppPrefs prefs) async {
    try {
      file.parent.createSync(recursive: true);
      file.writeAsStringSync(
        const JsonEncoder.withIndent('  ').convert(prefs.toJson()),
      );
    } catch (_) {
      // Preferences are not critical; keep the app usable if saving fails.
    }
  }
}
