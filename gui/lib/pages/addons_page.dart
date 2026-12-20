// SPDX-License-Identifier: GPL-3.0-or-later
//! Add-ons page: show Google apps, microG and Magisk state and confirmed steps.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../models.dart';
import '../widgets/common.dart';

class AddonsPage extends StatefulWidget {
  const AddonsPage({super.key, required this.controller});

  final AppController controller;

  @override
  State<AddonsPage> createState() => _AddonsPageState();
}

class _AddonsPageState extends State<AddonsPage> {
  AppController get c => widget.controller;

  final _panelKey = GlobalKey<_AddonsPanelState>();
  String? _selected;

  String? _currentName() {
    final instances = c.instances;
    if (instances.isEmpty) return null;
    final saved = _selected;
    if (saved != null && instances.any((i) => i.name == saved)) {
      return saved;
    }
    return instances
        .firstWhere(
          (i) => i.isRunning && !i.isPaused,
          orElse: () => instances.first,
        )
        .name;
  }

  InstanceInfo? _instanceNamed(String? name) {
    if (name == null) return null;
    for (final i in c.instances) {
      if (i.name == name) return i;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final instances = c.instances;
    final selectedName = _currentName();
    final selected = _instanceNamed(selectedName);
    final canUse = selected != null && selected.isRunning && !selected.isPaused;

    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 940),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageHeader(
                title: 'Add-ons',
                subtitle:
                    'See which add-ons an Android has and the steps to install or remove them.',
                actions: [
                  OutlinedButton.icon(
                    key: const Key('addons-refresh'),
                    onPressed: !canUse || c.busy
                        ? null
                        : () => _panelKey.currentState?.refresh(),
                    icon: const Icon(Icons.refresh),
                    label: const Text('Refresh'),
                  ),
                ],
              ),
              const SizedBox(height: 20),
              if (c.loading && instances.isEmpty)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 48),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (instances.isEmpty)
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'No Android yet',
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 6),
                        const Text(
                          'Create an Android first, then start it to see its add-ons here.',
                        ),
                      ],
                    ),
                  ),
                )
              else ...[
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(16),
                    child: DropdownButtonFormField<String>(
                      key: ValueKey('addons-instance-$selectedName'),
                      initialValue: selectedName,
                      isExpanded: true,
                      decoration: const InputDecoration(labelText: 'Android'),
                      items: instances
                          .map(
                            (i) => DropdownMenuItem(
                              value: i.name,
                              child: Text(
                                i.isRunning
                                    ? i.name
                                    : '${i.name} (stopped)',
                              ),
                            ),
                          )
                          .toList(),
                      onChanged: (v) {
                        if (v == null) return;
                        setState(() => _selected = v);
                      },
                    ),
                  ),
                ),
                const SizedBox(height: 16),
                if (selected != null && !selected.isRunning)
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(20),
                      child: Text(
                        'Start "${selected.name}" first. Add-ons need a running Android with USB debugging on.',
                      ),
                    ),
                  )
                else if (selected != null && selected.isPaused)
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(20),
                      child: Text(
                        'Resume "${selected.name}" first. It is paused.',
                      ),
                    ),
                  )
                else if (canUse)
                  _AddonsPanel(
                    key: _panelKey,
                    controller: c,
                    instance: selected,
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _AddonsPanel extends StatefulWidget {
  const _AddonsPanel({
    super.key,
    required this.controller,
    required this.instance,
  });

  final AppController controller;
  final InstanceInfo instance;

  @override
  State<_AddonsPanel> createState() => _AddonsPanelState();
}

class _AddonsPanelState extends State<_AddonsPanel> {
  AppController get c => widget.controller;
  String get _name => widget.instance.name;

  List<AddonInfo> _addons = const [];
  bool _loading = true;
  bool _hasLoaded = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _resetForLoad();
    _fetch(_name);
  }

  @override
  void didUpdateWidget(covariant _AddonsPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.instance.name != _name || oldWidget.controller != c) {
      _resetForLoad();
      _fetch(_name);
    }
  }

  void _resetForLoad() {
    _addons = const [];
    _error = null;
    _hasLoaded = false;
    _loading = true;
  }

  void refresh() {
    if (_loading) return;
    setState(_resetForLoad);
    _fetch(_name);
  }

  Future<void> _fetch(String name) async {
    try {
      final addons = await c.listAddons(name);
      if (!mounted || _name != name) return;
      setState(() {
        _addons = addons;
        _loading = false;
        _hasLoaded = true;
      });
    } catch (e) {
      if (!mounted || _name != name) return;
      var message = 'Could not read the add-ons: $e';
      if (e is PocketdroidException) {
        message = e.fix == null || e.fix!.isEmpty
            ? e.message
            : '${e.message}\n\n${e.fix}';
      }
      setState(() {
        _loading = false;
        _error = message;
      });
    }
  }

  Future<void> _showSteps(AddonInfo addon, bool install) async {
    final name = _name;
    final steps = install ? addon.installSteps : addon.removeSteps;
    final verb = install ? 'Install' : 'Remove';
    final action = install ? 'install' : 'remove';
    final ok = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('$verb ${addon.name} on "$name"?'),
        content: SizedBox(
          width: 560,
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (addon.warning.isNotEmpty) ...[
                  Text(addon.warning),
                  const SizedBox(height: 12),
                ],
                const Text(
                  'Pocketdroid does not change the Android for you. Read these steps, copy them, and follow them yourself.',
                ),
                const SizedBox(height: 12),
                for (var i = 0; i < steps.length; i++)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 6),
                    child: Text('${i + 1}. ${steps[i]}'),
                  ),
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            key: const Key('addon-steps-cancel'),
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            key: const Key('addon-steps-copy'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Copy steps'),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;
    final buffer = StringBuffer('${addon.name}: $action steps for "$name"\n\n');
    for (var i = 0; i < steps.length; i++) {
      buffer.writeln('${i + 1}. ${steps[i]}');
    }
    if (!mounted) return;
    showSnack(context, 'Copied the $action steps for ${addon.name}.');
    try {
      Clipboard.setData(
        ClipboardData(text: buffer.toString()),
      ).then((_) {}, onError: (Object _) {});
    } catch (_) {
      // The dialog still showed the steps; copying is a convenience.
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_error != null) {
      return ErrorBanner(message: _error!, onRetry: refresh);
    }
    if (_loading || !_hasLoaded) {
      return const Padding(
        padding: EdgeInsets.symmetric(vertical: 48),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    if (_addons.isEmpty) {
      return const Card(
        child: Padding(
          padding: EdgeInsets.all(20),
          child: Text('No add-ons are listed for this Android.'),
        ),
      );
    }
    final scheme = Theme.of(context).colorScheme;
    final supported = _addons.where((a) => a.supported).toList();
    final unsupported = _addons.where((a) => !a.supported).toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final addon in supported) ...[
          _AddonCard(
            addon: addon,
            onInstall: () => _showSteps(addon, true),
            onRemove: () => _showSteps(addon, false),
          ),
          const SizedBox(height: 12),
        ],
        if (unsupported.isNotEmpty) ...[
          const SizedBox(height: 8),
          Text(
            'Unsupported on this Android Version',
            key: const Key('addons-unsupported-title'),
            style: Theme.of(context).textTheme.titleSmall?.copyWith(
              color: scheme.onSurfaceVariant,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            'These add-ons do not work on this Android version. They are grayed out and cannot be selected.',
            style: Theme.of(context).textTheme.bodySmall?.copyWith(
              color: scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 10),
          for (final addon in unsupported) ...[
            _AddonCard(
              addon: addon,
              onInstall: null,
              onRemove: null,
            ),
            const SizedBox(height: 12),
          ],
        ],
        Text(
          'Pocketdroid only shows these steps. It does not change Android for you in this version.',
          style: Theme.of(context).textTheme.bodySmall?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
      ],
    );
  }
}

class _AddonCard extends StatelessWidget {
  const _AddonCard({
    required this.addon,
    required this.onInstall,
    required this.onRemove,
  });

  final AddonInfo addon;
  final VoidCallback? onInstall;
  final VoidCallback? onRemove;

  IconData get _icon {
    switch (addon.id) {
      case 'gapps':
        return Icons.store;
      case 'microg':
        return Icons.public;
      case 'magisk':
        return Icons.shield;
      case 'supersu':
        return Icons.verified_user_outlined;
      default:
        return Icons.extension;
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final enabled = addon.supported;
    return Opacity(
      opacity: enabled ? 1 : 0.55,
      child: Card(
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Icon(
                    _icon,
                    color: enabled ? scheme.primary : scheme.onSurfaceVariant,
                  ),
                  const SizedBox(width: 14),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          addon.name,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 4),
                        Text(addon.summary),
                      ],
                    ),
                  ),
                  const SizedBox(width: 12),
                  Wrap(
                    spacing: 6,
                    runSpacing: 6,
                    alignment: WrapAlignment.end,
                    children: [
                      _Chip(
                        label: addon.installed ? 'Installed' : 'Not installed',
                        color: addon.installed
                            ? scheme.secondaryContainer
                            : scheme.surfaceContainerHighest,
                        textColor: addon.installed
                            ? scheme.onSecondaryContainer
                            : scheme.onSurfaceVariant,
                      ),
                      if (addon.creationOnly)
                        _Chip(
                          label: 'Creation only',
                          color: scheme.surfaceContainerHighest,
                          textColor: scheme.onSurfaceVariant,
                        ),
                    ],
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Text(addon.detail),
              if (addon.supportNote.isNotEmpty) ...[
                const SizedBox(height: 6),
                Text(
                  addon.supportNote,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                    fontStyle: FontStyle.italic,
                  ),
                ),
              ],
              if (addon.warning.isNotEmpty) ...[
                const SizedBox(height: 6),
                Text(
                  addon.warning,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
              const SizedBox(height: 12),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  OutlinedButton.icon(
                    key: ValueKey('addon-install-${addon.id}'),
                    onPressed: onInstall,
                    icon: const Icon(Icons.download_outlined),
                    label: const Text('Install steps'),
                  ),
                  OutlinedButton.icon(
                    key: ValueKey('addon-remove-${addon.id}'),
                    onPressed: onRemove,
                    icon: const Icon(Icons.delete_outline),
                    label: const Text('Remove steps'),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Chip extends StatelessWidget {
  const _Chip({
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
