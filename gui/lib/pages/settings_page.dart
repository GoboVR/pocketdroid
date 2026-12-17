// SPDX-License-Identifier: GPL-3.0-or-later
//! App settings: look, simple mode and larger text.

import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../prefs.dart';
import '../widgets/common.dart';

class SettingsPage extends StatelessWidget {
  const SettingsPage({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final prefs = controller.prefs;
    final info = controller.info;
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 820),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const PageHeader(
                title: 'Settings',
                subtitle: 'Choose how Pocketdroid looks and how much it shows.',
              ),
              const SizedBox(height: 20),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(18),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        'Look',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 12),
                      SegmentedButton<AppThemeChoice>(
                        key: const Key('settings-theme'),
                        segments: const [
                          ButtonSegment(
                            value: AppThemeChoice.system,
                            icon: Icon(Icons.brightness_auto),
                            label: Text('Same as PC'),
                          ),
                          ButtonSegment(
                            value: AppThemeChoice.light,
                            icon: Icon(Icons.light_mode_outlined),
                            label: Text('Light'),
                          ),
                          ButtonSegment(
                            value: AppThemeChoice.dark,
                            icon: Icon(Icons.dark_mode_outlined),
                            label: Text('Dark'),
                          ),
                        ],
                        selected: {prefs.theme},
                        onSelectionChanged: (s) {
                          controller.updatePrefs(prefs.copyWith(theme: s.first));
                        },
                      ),
                      const SizedBox(height: 8),
                      SwitchListTile(
                        key: const Key('settings-large-text'),
                        contentPadding: EdgeInsets.zero,
                        value: prefs.largeText,
                        onChanged: (v) {
                          controller.updatePrefs(prefs.copyWith(largeText: v));
                        },
                        title: const Text('Larger text'),
                        subtitle: const Text(
                          'Make all text in the app bigger and easier to read.',
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 16),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(18),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        'Mode',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 4),
                      SwitchListTile(
                        key: const Key('settings-simple-mode'),
                        contentPadding: EdgeInsets.zero,
                        value: prefs.simpleMode,
                        onChanged: (v) {
                          controller.updatePrefs(prefs.copyWith(simpleMode: v));
                        },
                        title: const Text('Simple mode'),
                        subtitle: const Text(
                          'Show only the basic choices. Turn it off to choose CPU cores, memory, storage, graphics and more details.',
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              if (info != null) ...[
                const SizedBox(height: 16),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(18),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          'Data folder',
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 8),
                        SelectableText(info.dataDir),
                        const SizedBox(height: 6),
                        Text(
                          'Pocketdroid keeps Android instances, downloads and logs here. Moving the folder comes in a later version.',
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
