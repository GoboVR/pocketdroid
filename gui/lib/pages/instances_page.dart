// SPDX-License-Identifier: GPL-3.0-or-later
//! The Android instances page.

import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../create_wizard.dart';
import '../device_viewer.dart';
import '../models.dart';
import '../widgets/common.dart';

class InstancesPage extends StatefulWidget {
  const InstancesPage({super.key, required this.controller});

  final AppController controller;

  @override
  State<InstancesPage> createState() => _InstancesPageState();
}

class _InstancesPageState extends State<InstancesPage> {
  AppController get c => widget.controller;

  Future<void> _openWizard() async {
    final result = await Navigator.of(context).push<CreateResult>(
      MaterialPageRoute(builder: (_) => CreateWizardPage(controller: c)),
    );
    if (!mounted || result == null) return;
    await c.refreshInstances();
  }

  Future<void> _run(Future<void> Function() action) async {
    try {
      await action();
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
    }
  }

  Future<void> _runSetup(InstanceInfo instance) async {
    try {
      final outcome = await c.runSetup(instance.name);
      if (!mounted) return;
      if (outcome.done) {
        showSnack(context, outcome.message);
      } else if (instance.isLegacyIso) {
        await showInfoDialog(
          context,
          title: 'Android was not installed',
          message:
              '${outcome.message}\n\nStart ${instance.name} in a window and choose Installation in the ${instance.bootMenuName} boot menu. After the install finishes, tap Install Android on its card again.',
        );
      } else {
        await showInfoDialog(
          context,
          title: 'Setup did not finish',
          message:
              '${outcome.message}\n\nYou can start ${instance.name} in a window and finish the Android welcome screen by hand. Then run setup again.',
        );
      }
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
    }
  }

  Future<void> _startFramed(InstanceInfo instance) async {
    try {
      final started = await c.start(instance.name, framed: true);
      final port = started.vncPort;
      if (!mounted) return;
      if (port == null) {
        await showInfoDialog(
          context,
          title: 'No screen stream',
          message:
              'Pocketdroid could not open the frame window for ${instance.name}. Start it in the normal window instead.',
        );
        return;
      }
      await Navigator.of(context).push<void>(
        MaterialPageRoute(
          builder: (_) => DeviceViewerPage(
            controller: c,
            instance: started,
            vncPort: port,
          ),
        ),
      );
      if (mounted) await c.refreshInstances();
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
    }
  }

  Future<void> _showScreen(InstanceInfo instance) async {
    final port = instance.vncPort;
    if (port == null) return;
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => DeviceViewerPage(
          controller: c,
          instance: instance,
          vncPort: port,
        ),
      ),
    );
    if (mounted) await c.refreshInstances();
  }

  Future<void> _delete(InstanceInfo instance) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Delete "${instance.name}"?'),
        content: const Text(
          'This deletes the Android and all its apps and data. This cannot be undone.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Delete'),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;
    await _run(() => c.delete(instance.name));
  }

  Future<void> _rename(InstanceInfo instance) async {
    final controller = TextEditingController(text: instance.name);
    final newName = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Rename Android'),
        content: TextField(
          controller: controller,
          autofocus: true,
          decoration: const InputDecoration(labelText: 'Name'),
          onSubmitted: (v) => Navigator.pop(context, v.trim()),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: const Text('Rename'),
          ),
        ],
      ),
    );
    controller.dispose();
    if (newName == null || newName.isEmpty || newName == instance.name) {
      return;
    }
    if (!mounted) return;
    await _run(() => c.rename(instance.name, newName));
  }

  Future<void> _clone(InstanceInfo instance) async {
    final controller = TextEditingController(text: '${instance.name} copy');
    final newName = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Copy Android'),
        content: TextField(
          controller: controller,
          autofocus: true,
          decoration: const InputDecoration(labelText: 'Name for the copy'),
          onSubmitted: (v) => Navigator.pop(context, v.trim()),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: const Text('Copy'),
          ),
        ],
      ),
    );
    controller.dispose();
    if (newName == null || newName.isEmpty) return;
    if (!mounted) return;
    await _run(() => c.clone(instance.name, newName));
  }

  @override
  Widget build(BuildContext context) {
    final doctor = c.doctor;
    final instances = c.instances;
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 980),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageHeader(
                title: 'My Androids',
                subtitle: 'Create and run Android virtual machines on this PC.',
                actions: [
                  FilledButton.icon(
                    onPressed: c.busy || c.loading ? null : _openWizard,
                    icon: const Icon(Icons.add),
                    label: const Text('New Android'),
                  ),
                ],
              ),
              if (c.error != null) ...[
                const SizedBox(height: 16),
                ErrorBanner(
                  message: c.error!,
                  onRetry: c.loading ? null : c.initialize,
                ),
              ],
              if (doctor != null && !doctor.ready) ...[
                const SizedBox(height: 16),
                _DoctorWarning(controller: c),
              ],
              const SizedBox(height: 20),
              if (c.loading && c.instances.isEmpty)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 64),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (instances.isEmpty)
                _EmptyState(onCreate: c.busy ? null : _openWizard)
              else
                ...instances.map(
                  (instance) => Padding(
                    padding: const EdgeInsets.only(bottom: 14),
                    child: _InstanceCard(
                      instance: instance,
                      controller: c,
                      onStart: (headless) =>
                          _run(() => c.start(instance.name, headless: headless)),
                      onStop: () => _run(() => c.stop(instance.name)),
                      onPause: () => _run(() => c.pause(instance.name)),
                      onResume: () => _run(() => c.resume(instance.name)),
                      onSetup: () => _runSetup(instance),
                      onStartFramed: () => _startFramed(instance),
                      onShowScreen: () => _showScreen(instance),
                      onDelete: () => _delete(instance),
                      onRename: () => _rename(instance),
                      onClone: () => _clone(instance),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _DoctorWarning extends StatelessWidget {
  const _DoctorWarning({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: scheme.errorContainer,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Row(
        children: [
          Icon(Icons.warning_amber_rounded, color: scheme.onErrorContainer),
          const SizedBox(width: 12),
          Expanded(
            child: Text(
              'This PC needs attention before Android can run well. Open Check PC for the steps.',
              style: TextStyle(color: scheme.onErrorContainer),
            ),
          ),
          TextButton(
            onPressed: controller.refreshDoctor,
            child: const Text('Check again'),
          ),
        ],
      ),
    );
  }
}

class _EmptyState extends StatelessWidget {
  const _EmptyState({required this.onCreate});

  final VoidCallback? onCreate;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 44),
        child: Column(
          children: [
            Icon(Icons.phone_android, size: 64, color: scheme.primary),
            const SizedBox(height: 16),
            Text(
              'No Android yet',
              style: Theme.of(context).textTheme.headlineSmall,
            ),
            const SizedBox(height: 8),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 520),
              child: const Text(
                'Create an Android. Pocketdroid downloads it once, sets it up or installs it, and then you can start it any time.',
                textAlign: TextAlign.center,
              ),
            ),
            const SizedBox(height: 20),
            FilledButton.icon(
              onPressed: onCreate,
              icon: const Icon(Icons.add),
              label: const Text('Create my first Android'),
            ),
          ],
        ),
      ),
    );
  }
}

class _InstanceCard extends StatelessWidget {
  const _InstanceCard({
    required this.instance,
    required this.controller,
    required this.onStart,
    required this.onStop,
    required this.onPause,
    required this.onResume,
    required this.onSetup,
    required this.onStartFramed,
    required this.onShowScreen,
    required this.onDelete,
    required this.onRename,
    required this.onClone,
  });

  final InstanceInfo instance;
  final AppController controller;
  final ValueChanged<bool> onStart;
  final VoidCallback onStop;
  final VoidCallback onPause;
  final VoidCallback onResume;
  final VoidCallback onSetup;
  final VoidCallback onStartFramed;
  final VoidCallback onShowScreen;
  final VoidCallback onDelete;
  final VoidCallback onRename;
  final VoidCallback onClone;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final blocked = controller.busy;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Container(
                  width: 46,
                  height: 46,
                  decoration: BoxDecoration(
                    color: scheme.primaryContainer,
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: Icon(Icons.android, color: scheme.onPrimaryContainer),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        instance.name,
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${instance.versionName} • ${instance.archName}',
                        style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      const SizedBox(height: 10),
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: [
                          _StateChip(instance: instance),
                          _SetupChip(
                            done: instance.preSetupDone,
                            legacy: instance.isLegacyIso,
                          ),
                          if (instance.experimental)
                            _LabelChip(
                              label: 'Experimental',
                              color: scheme.tertiaryContainer,
                              textColor: scheme.onTertiaryContainer,
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
                PopupMenuButton<String>(
                  tooltip: 'More actions',
                  enabled: !blocked,
                  onSelected: (value) {
                    switch (value) {
                      case 'rename':
                        onRename();
                      case 'clone':
                        onClone();
                      case 'delete':
                        onDelete();
                    }
                  },
                  itemBuilder: (context) => [
                    const PopupMenuItem(
                      value: 'rename',
                      child: Text('Rename'),
                    ),
                    const PopupMenuItem(
                      value: 'clone',
                      child: Text('Copy'),
                    ),
                    const PopupMenuItem(
                      value: 'delete',
                      child: Text('Delete'),
                    ),
                  ],
                ),
              ],
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 16,
              runSpacing: 4,
              children: [
                _Meta(icon: Icons.language, text: instance.language),
                _Meta(icon: Icons.contrast, text: instance.theme),
                _Meta(icon: Icons.schedule, text: instance.timezone),
                _Meta(
                  icon: instance.isLegacyIso
                      ? Icons.desktop_windows_outlined
                      : instance.screenKind == 'phone'
                      ? Icons.smartphone
                      : instance.screenKind == 'tablet'
                      ? Icons.tablet_mac
                      : Icons.desktop_windows,
                  text: instance.isLegacyIso
                      ? instance.legacyScreenText
                      : '${instance.screenName} ${instance.width}×${instance.height}',
                ),
                if (!controller.prefs.simpleMode) ...[
                  _Meta(
                    icon: Icons.memory,
                    text: '${instance.cpus} cores, ${instance.ramMb} MB RAM',
                  ),
                  _Meta(
                    icon: Icons.sd_storage_outlined,
                    text: '${instance.storageGb} GB',
                  ),
                ],
              ],
            ),
            if (instance.isRunning) ...[
              const SizedBox(height: 10),
              Wrap(
                spacing: 16,
                runSpacing: 4,
                children: [
                  if (instance.adbPort != null)
                    _Meta(
                      icon: Icons.usb,
                      text: 'adb 127.0.0.1:${instance.adbPort}',
                    ),
                  if (instance.vncPort != null)
                    const _Meta(
                      icon: Icons.smartphone,
                      text: 'Framed screen',
                    )
                  else if (instance.headless != null)
                    _Meta(
                      icon: Icons.desktop_windows_outlined,
                      text: instance.isHeadless
                          ? 'Background (no window)'
                          : 'Window',
                    ),
                  if (instance.accel != null)
                    _Meta(
                      icon: Icons.speed,
                      text: instance.accel == 'tcg'
                          ? 'Slow mode (no hardware speed-up)'
                          : 'Fast (${instance.accel!.toUpperCase()})',
                    ),
                ],
              ),
            ],
            const SizedBox(height: 14),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                if (instance.isStopped) ...[
                  FilledButton.icon(
                    onPressed: blocked ? null : () => onStart(false),
                    icon: const Icon(Icons.play_arrow),
                    label: const Text('Start'),
                  ),
                  OutlinedButton.icon(
                    onPressed: blocked ? null : onStartFramed,
                    icon: const Icon(Icons.smartphone),
                    label: const Text('Start with frame'),
                  ),
                  OutlinedButton.icon(
                    onPressed: blocked ? null : () => onStart(true),
                    icon: const Icon(Icons.desktop_access_disabled),
                    label: const Text('Start in background'),
                  ),
                  if (!instance.preSetupDone)
                    OutlinedButton.icon(
                      onPressed: blocked ? null : onSetup,
                      icon: const Icon(Icons.build_circle_outlined),
                      label: Text(
                        instance.isLegacyIso ? 'Install Android' : 'Finish setup',
                      ),
                    ),
                ],
                if (instance.isFramed)
                  FilledButton.tonalIcon(
                    onPressed: blocked ? null : onShowScreen,
                    icon: const Icon(Icons.smartphone),
                    label: const Text('Show screen'),
                  ),
                if (instance.isRunning && !instance.isPaused) ...[
                  FilledButton.tonalIcon(
                    onPressed: blocked ? null : onPause,
                    icon: const Icon(Icons.pause),
                    label: const Text('Pause'),
                  ),
                  OutlinedButton.icon(
                    onPressed: blocked ? null : onStop,
                    icon: const Icon(Icons.stop),
                    label: const Text('Stop'),
                  ),
                ],
                if (instance.isPaused) ...[
                  FilledButton.icon(
                    onPressed: blocked ? null : onResume,
                    icon: const Icon(Icons.play_arrow),
                    label: const Text('Resume'),
                  ),
                  OutlinedButton.icon(
                    onPressed: blocked ? null : onStop,
                    icon: const Icon(Icons.stop),
                    label: const Text('Stop'),
                  ),
                ],
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _StateChip extends StatelessWidget {
  const _StateChip({required this.instance});

  final InstanceInfo instance;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final label = instance.isPaused
        ? 'Paused'
        : instance.isRunning
        ? 'Running'
        : 'Stopped';
    final color = instance.isRunning
        ? scheme.primaryContainer
        : scheme.surfaceContainerHighest;
    final textColor = instance.isRunning
        ? scheme.onPrimaryContainer
        : scheme.onSurfaceVariant;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(20),
      ),
      child: Text(
        label,
        style: TextStyle(
          color: textColor,
          fontWeight: FontWeight.w600,
          fontSize: 12,
        ),
      ),
    );
  }
}

class _LabelChip extends StatelessWidget {
  const _LabelChip({
    required this.label,
    required this.color,
    required this.textColor,
  });

  final String label;
  final Color color;
  final Color textColor;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(20),
      ),
      child: Text(
        label,
        style: TextStyle(
          color: textColor,
          fontWeight: FontWeight.w600,
          fontSize: 12,
        ),
      ),
    );
  }
}

class _SetupChip extends StatelessWidget {
  const _SetupChip({required this.done, this.legacy = false});

  final bool done;
  final bool legacy;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color = done ? scheme.secondaryContainer : scheme.errorContainer;
    final textColor = done
        ? scheme.onSecondaryContainer
        : scheme.onErrorContainer;
    final label = legacy
        ? (done ? 'Installed' : 'Not installed')
        : (done ? 'Setup done' : 'Setup needed');
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(20),
      ),
      child: Text(
        label,
        style: TextStyle(
          color: textColor,
          fontWeight: FontWeight.w600,
          fontSize: 12,
        ),
      ),
    );
  }
}

class _Meta extends StatelessWidget {
  const _Meta({required this.icon, required this.text});

  final IconData icon;
  final String text;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(icon, size: 16, color: scheme.onSurfaceVariant),
        const SizedBox(width: 5),
        Text(
          text,
          style: Theme.of(context).textTheme.bodySmall?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
      ],
    );
  }
}
