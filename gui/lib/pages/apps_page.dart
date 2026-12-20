// SPDX-License-Identifier: GPL-3.0-or-later
//! Apps page: see and manage the user apps inside a running Android.

import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../models.dart';
import '../widgets/common.dart';

class AppsPage extends StatefulWidget {
  const AppsPage({super.key, required this.controller});

  final AppController controller;

  @override
  State<AppsPage> createState() => _AppsPageState();
}

class _AppsPageState extends State<AppsPage> {
  AppController get c => widget.controller;

  final _panelKey = GlobalKey<_AppsPanelState>();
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
          constraints: const BoxConstraints(maxWidth: 900),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageHeader(
                title: 'Apps',
                subtitle: 'See and manage apps inside a running Android.',
                actions: [
                  OutlinedButton.icon(
                    key: const Key('apps-refresh'),
                    onPressed: !canUse || c.busy
                        ? null
                        : () => _panelKey.currentState?.refresh(),
                    icon: const Icon(Icons.refresh),
                    label: const Text('Refresh'),
                  ),
                  FilledButton.icon(
                    key: const Key('apps-install'),
                    onPressed: !canUse || c.busy
                        ? null
                        : () => _panelKey.currentState?.installApk(),
                    icon: const Icon(Icons.install_mobile),
                    label: const Text('Install APK'),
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
                          'Create an Android first, then start it to see its apps here.',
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
                      key: ValueKey('apps-instance-$selectedName'),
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
                        'Start "${selected.name}" first. Apps need a running Android with USB debugging on.',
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
                  _AppsPanel(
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

class _AppsPanel extends StatefulWidget {
  const _AppsPanel({
    super.key,
    required this.controller,
    required this.instance,
  });

  final AppController controller;
  final InstanceInfo instance;

  @override
  State<_AppsPanel> createState() => _AppsPanelState();
}

class _AppsPanelState extends State<_AppsPanel> {
  AppController get c => widget.controller;
  String get _name => widget.instance.name;

  List<InstalledApp> _apps = const [];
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
  void didUpdateWidget(covariant _AppsPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.instance.name != _name || oldWidget.controller != c) {
      _resetForLoad();
      _fetch(_name);
    }
  }

  void _resetForLoad() {
    _apps = const [];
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
      final apps = await c.listApps(name);
      if (!mounted || _name != name) return;
      setState(() {
        _apps = apps;
        _loading = false;
        _hasLoaded = true;
      });
    } catch (e) {
      if (!mounted || _name != name) return;
      var message = 'Could not read the apps: $e';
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

  Future<void> _launch(InstalledApp app) async {
    try {
      await c.launchApp(_name, app.package);
      if (!mounted) return;
      showSnack(context, 'Asked Android to open ${app.package}.');
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
    }
  }

  Future<void> _uninstall(InstalledApp app) async {
    final name = _name;
    final ok = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('Uninstall ${app.package}?'),
        content: Text(
          'This removes the app and its data from "$name". This cannot be undone.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Uninstall'),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;
    try {
      await c.uninstallApp(name, app.package);
      if (!mounted || _name != name) return;
      showSnack(context, 'Uninstalled ${app.package}.');
      refresh();
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
    }
  }

  Future<void> installApk() async {
    final name = _name;
    final controller = TextEditingController();
    final path = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Install APK'),
        content: SizedBox(
          width: 460,
          child: TextField(
            key: const Key('apps-apk-path'),
            controller: controller,
            autofocus: true,
            decoration: const InputDecoration(
              labelText: 'Full path to the .apk file',
              helperText: 'For example /home/you/Downloads/app.apk',
            ),
            onSubmitted: (v) => Navigator.pop(context, v.trim()),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text.trim()),
            child: const Text('Install'),
          ),
        ],
      ),
    );
    controller.dispose();
    if (path == null || path.isEmpty || !mounted) return;
    try {
      await c.installApk(name, path);
      if (!mounted || _name != name) return;
      showSnack(context, 'Installed $path.');
      refresh();
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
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
    if (_apps.isEmpty) {
      return Card(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'No user apps found',
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const SizedBox(height: 6),
              const Text('Install an .apk file to add an app to this Android.'),
            ],
          ),
        ),
      );
    }
    return Card(
      child: Column(
        children: [
          for (var i = 0; i < _apps.length; i++) ...[
            if (i > 0) const Divider(height: 1),
            _AppRow(
              app: _apps[i],
              enabled: !c.busy,
              onOpen: () => _launch(_apps[i]),
              onUninstall: () => _uninstall(_apps[i]),
            ),
          ],
        ],
      ),
    );
  }
}

class _AppRow extends StatelessWidget {
  const _AppRow({
    required this.app,
    required this.enabled,
    required this.onOpen,
    required this.onUninstall,
  });

  final InstalledApp app;
  final bool enabled;
  final VoidCallback onOpen;
  final VoidCallback onUninstall;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ListTile(
      leading: Icon(Icons.android, color: scheme.primary),
      title: Text(app.package),
      subtitle: const Text('User app'),
      trailing: Wrap(
        spacing: 4,
        children: [
          TextButton(
            key: ValueKey('app-open-${app.package}'),
            onPressed: enabled ? onOpen : null,
            child: const Text('Open'),
          ),
          TextButton(
            key: ValueKey('app-uninstall-${app.package}'),
            onPressed: enabled ? onUninstall : null,
            child: const Text('Uninstall'),
          ),
        ],
      ),
    );
  }
}
