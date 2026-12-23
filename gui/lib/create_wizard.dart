// SPDX-License-Identifier: GPL-3.0-or-later
//! The "New Android" wizard: name, version, language, look and time zone.

import 'package:material_ui/material_ui.dart';

import 'app_controller.dart';
import 'models.dart';
import 'widgets/common.dart';

class CreateWizardPage extends StatefulWidget {
  const CreateWizardPage({super.key, required this.controller});

  final AppController controller;

  @override
  State<CreateWizardPage> createState() => _CreateWizardPageState();
}

class _CreateWizardPageState extends State<CreateWizardPage> {
  final _formKey = GlobalKey<FormState>();
  final _name = TextEditingController(text: 'My Android');
  final _language = TextEditingController(text: 'en-US');
  final _timezone = TextEditingController(text: 'UTC');

  String? _versionId;
  String _androidTheme = 'dark';
  String _display = 'desktop';
  int _cpus = 2;
  int _ramMb = 3072;
  int _storageGb = 16;
  String _arch = '';
  String _gpuMode = 'auto';
  bool _autoSetup = true;

  bool _creating = false;
  CreateResult? _result;
  String? _error;
  String? _fix;

  AppController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    _pickVersion();
    if (c.versions.isEmpty) {
      c.initialize().then((_) {
        if (!mounted) return;
        setState(_pickVersion);
      });
    }
  }

  void _pickVersion() {
    if (c.versions.isEmpty) return;
    final recommended = c.versions.where((v) => v.recommended);
    final pool = recommended.isNotEmpty ? recommended : c.versions;
    if (_versionId == null ||
        !c.versions.any((v) => v.id == _versionId)) {
      _versionId = pool.first.id;
    }
  }

  @override
  void dispose() {
    _name.dispose();
    _language.dispose();
    _timezone.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    if (!(_formKey.currentState?.validate() ?? false)) return;
    final version = _versionId;
    if (version == null) {
      setState(() {
        _error = 'Choose an Android version first.';
        _fix = null;
      });
      return;
    }
    setState(() {
      _creating = true;
      _error = null;
      _fix = null;
    });
    try {
      final result = await c.create(
        CreateOptions(
          name: _name.text.trim(),
          versionId: version,
          language: _language.text.trim(),
          theme: _androidTheme,
          timezone: _timezone.text.trim(),
          arch: _arch.isEmpty ? null : _arch,
          cpus: _cpus,
          ramMb: _ramMb,
          storageGb: _storageGb,
          gpuMode: _gpuMode,
          display: _display,
          noSetup: !_autoSetup,
        ),
      );
      if (!mounted) return;
      setState(() {
        _creating = false;
        _result = result;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _creating = false;
        if (e is PocketdroidException) {
          _error = e.message;
          _fix = e.fix;
        } else {
          _error = 'Could not create the Android: $e';
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('New Android')),
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: _result != null
                  ? _ResultView(
                      result: _result!,
                      controller: c,
                      onDone: () => Navigator.pop(context, _result),
                    )
                  : _creating
                  ? _ProgressView(name: _name.text.trim())
                  : _buildForm(context),
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildForm(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final versions = c.versions;
    final selectedVersion = versions.where((v) => v.id == _versionId);
    final isIso = selectedVersion.isNotEmpty && selectedVersion.first.kind == 'iso';
    final isTv = selectedVersion.isNotEmpty && selectedVersion.first.id.startsWith('lineage-tv-');
    return Form(
      key: _formKey,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (_error != null) ...[
            Container(
              padding: const EdgeInsets.all(14),
              decoration: BoxDecoration(
                color: scheme.errorContainer,
                borderRadius: BorderRadius.circular(12),
              ),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Icon(Icons.error_outline, color: scheme.onErrorContainer),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          _error!,
                          style: TextStyle(color: scheme.onErrorContainer),
                        ),
                        if (_fix != null && _fix!.isNotEmpty) ...[
                          const SizedBox(height: 6),
                          Text(
                            _fix!,
                            style: TextStyle(color: scheme.onErrorContainer),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 16),
          ],
          _Section(
            title: 'Name and version',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                TextFormField(
                  key: const Key('create-name'),
                  controller: _name,
                  decoration: const InputDecoration(
                    labelText: 'Name',
                    hintText: 'My Android',
                  ),
                  validator: (v) {
                    if (v == null || v.trim().isEmpty) {
                      return 'Give the Android a name.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 18),
                Text(
                  'Android version',
                  style: Theme.of(context).textTheme.titleSmall,
                ),
                const SizedBox(height: 8),
                if (versions.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(16),
                    child: Row(
                      children: [
                        const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        ),
                        const SizedBox(width: 12),
                        Expanded(
                          child: Text(
                            c.error ?? 'Loading Android versions…',
                          ),
                        ),
                        TextButton(
                          onPressed: () async {
                            await c.initialize();
                            if (mounted) setState(_pickVersion);
                          },
                          child: const Text('Try again'),
                        ),
                      ],
                    ),
                  )
                else
                  ...versions.map(
                    (v) => _VersionTile(
                      version: v,
                      selected: v.id == _versionId,
                      onTap: () => setState(() => _versionId = v.id),
                    ),
                  ),
                if (c.error != null && versions.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  ErrorBanner(
                    message: c.error!,
                    onRetry: () async {
                      await c.initialize();
                      if (mounted) setState(_pickVersion);
                    },
                  ),
                ],
              ],
            ),
          ),
          if (!isIso) ...[
          const SizedBox(height: 16),
          _Section(
            title: 'Screen shape',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SegmentedButton<String>(
                  key: const Key('create-display'),
                  segments: const [
                    ButtonSegment(
                      value: 'phone',
                      icon: Icon(Icons.smartphone),
                      label: Text('Phone'),
                    ),
                    ButtonSegment(
                      value: 'tablet',
                      icon: Icon(Icons.tablet_mac),
                      label: Text('Tablet'),
                    ),
                    ButtonSegment(
                      value: 'desktop',
                      icon: Icon(Icons.desktop_windows),
                      label: Text('Desktop'),
                    ),
                  ],
                  selected: {_display},
                  onSelectionChanged: (s) => setState(() => _display = s.first),
                ),
                const SizedBox(height: 8),
                Text(
                  _display == 'phone'
                      ? 'Tall phone screen: 720 × 1560 at 320 dpi. You can also start it inside a phone frame.'
                      : _display == 'tablet'
                      ? 'Tablet screen: 1200 × 1920 at 240 dpi. You can also start it inside a tablet frame.'
                      : 'Wide desktop screen: 1280 × 800 at 240 dpi.',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ],
            ),
          ),
          const SizedBox(height: 16),
          _Section(
            title: 'Android look and language',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  'Look',
                  style: Theme.of(context).textTheme.titleSmall,
                ),
                const SizedBox(height: 8),
                SegmentedButton<String>(
                  key: const Key('create-android-theme'),
                  segments: const [
                    ButtonSegment(
                      value: 'dark',
                      icon: Icon(Icons.dark_mode_outlined),
                      label: Text('Dark'),
                    ),
                    ButtonSegment(
                      value: 'light',
                      icon: Icon(Icons.light_mode_outlined),
                      label: Text('Light'),
                    ),
                  ],
                  selected: {_androidTheme},
                  onSelectionChanged: (s) =>
                      setState(() => _androidTheme = s.first),
                ),
                const SizedBox(height: 18),
                TextFormField(
                  key: const Key('create-language'),
                  controller: _language,
                  decoration: const InputDecoration(
                    labelText: 'Language',
                    helperText: 'For example en-US or de-DE',
                  ),
                  validator: (v) {
                    final t = (v ?? '').trim();
                    if (!RegExp(
                      r'^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$',
                    ).hasMatch(t)) {
                      return 'Use a language tag such as en-US or de-DE.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 12),
                TextFormField(
                  key: const Key('create-timezone'),
                  controller: _timezone,
                  decoration: const InputDecoration(
                    labelText: 'Time zone',
                    helperText: 'For example Europe/Berlin or UTC',
                  ),
                  validator: (v) {
                    final t = (v ?? '').trim();
                    if (!RegExp(r'^[A-Za-z0-9_+\-/]+$').hasMatch(t)) {
                      return 'Use a time zone name such as Europe/Berlin or UTC.';
                    }
                    return null;
                  },
                ),
              ],
            ),
          ),
          ],
          const SizedBox(height: 16),
          _Section(
            title: isIso ? 'Install Android' : 'Set up Android',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  value: _autoSetup,
                  onChanged: (v) => setState(() => _autoSetup = v),
                  title: Text(
                    isIso
                        ? 'Install Android automatically'
                        : 'Set up Android automatically',
                  ),
                  subtitle: Text(
                    isTv
                        ? 'Downloads the ISO once. LineageOS TV installs by hand: start it in a window, pick Install LineageOS 21.0, open Install BlissOS, choose GRUB and Erase disk, then Install and Finish.'
                        : isIso
                        ? 'Downloads the ISO, installs Android to the virtual disk with the legacy BIOS installer and finishes the first setup. Takes a few minutes on first use. Turn it off to install by hand in a window.'
                        : 'Finishes the welcome screen, turns on USB debugging and applies the choices above. Takes a few minutes on first use.',
                  ),
                ),
                if (!c.prefs.simpleMode) ...[
                  const SizedBox(height: 8),
                  Text(
                    'More options',
                    style: Theme.of(context).textTheme.titleSmall,
                  ),
                  const SizedBox(height: 10),
                  Wrap(
                    spacing: 12,
                    runSpacing: 12,
                    children: [
                      SizedBox(
                        width: 170,
                        child: DropdownButtonFormField<int>(
                          key: const Key('create-cpus'),
                          isExpanded: true,
                          initialValue: _cpus,
                          decoration: const InputDecoration(
                            labelText: 'CPU cores',
                          ),
                          items: const [1, 2, 4, 6, 8]
                              .map(
                                (v) => DropdownMenuItem(
                                  value: v,
                                  child: Text('$v'),
                                ),
                              )
                              .toList(),
                          onChanged: (v) =>
                              setState(() => _cpus = v ?? _cpus),
                        ),
                      ),
                      SizedBox(
                        width: 170,
                        child: DropdownButtonFormField<int>(
                          key: const Key('create-ram'),
                          isExpanded: true,
                          initialValue: _ramMb,
                          decoration: const InputDecoration(
                            labelText: 'Memory (MB)',
                          ),
                          items: const [2048, 3072, 4096, 6144, 8192]
                              .map(
                                (v) => DropdownMenuItem(
                                  value: v,
                                  child: Text('$v'),
                                ),
                              )
                              .toList(),
                          onChanged: (v) =>
                              setState(() => _ramMb = v ?? _ramMb),
                        ),
                      ),
                      SizedBox(
                        width: 170,
                        child: DropdownButtonFormField<int>(
                          key: const Key('create-storage'),
                          isExpanded: true,
                          initialValue: _storageGb,
                          decoration: const InputDecoration(
                            labelText: 'Storage (GB)',
                          ),
                          items: const [16, 32, 64]
                              .map(
                                (v) => DropdownMenuItem(
                                  value: v,
                                  child: Text('$v'),
                                ),
                              )
                              .toList(),
                          onChanged: (v) =>
                              setState(() => _storageGb = v ?? _storageGb),
                        ),
                      ),
                      SizedBox(
                        width: 210,
                        child: DropdownButtonFormField<String>(
                          key: const Key('create-arch'),
                          isExpanded: true,
                          initialValue: _arch,
                          decoration: const InputDecoration(
                            labelText: 'Chip type',
                          ),
                          items: const [
                            DropdownMenuItem(
                              value: '',
                              child: Text('Automatic (this PC)'),
                            ),
                            DropdownMenuItem(
                              value: 'x86_64',
                              child: Text('x86_64'),
                            ),
                            DropdownMenuItem(
                              value: 'arm64',
                              child: Text('arm64'),
                            ),
                          ],
                          onChanged: (v) =>
                              setState(() => _arch = v ?? _arch),
                        ),
                      ),
                      SizedBox(
                        width: 210,
                        child: DropdownButtonFormField<String>(
                          key: const Key('create-gpu'),
                          isExpanded: true,
                          initialValue: _gpuMode,
                          decoration: const InputDecoration(
                            labelText: 'Graphics',
                          ),
                          items: const [
                            DropdownMenuItem(
                              value: 'auto',
                              child: Text('Automatic (recommended)'),
                            ),
                            DropdownMenuItem(
                              value: 'software',
                              child: Text('Software'),
                            ),
                            DropdownMenuItem(
                              value: 'hardware',
                              child: Text('Hardware (experimental)'),
                            ),
                          ],
                          onChanged: (v) =>
                              setState(() => _gpuMode = v ?? _gpuMode),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  Text(
                    'Hardware graphics is experimental and can crash some Windows graphics drivers. Keep Automatic unless you want to try it.',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ] else ...[
                  const SizedBox(height: 4),
                  Text(
                    'Simple mode is on. Turn it off in Settings to choose CPU cores, memory, storage and graphics.',
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(height: 20),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              TextButton(
                onPressed: () => Navigator.pop(context),
                child: const Text('Cancel'),
              ),
              const SizedBox(width: 8),
              FilledButton.icon(
                key: const Key('create-submit'),
                onPressed: _submit,
                icon: const Icon(Icons.add),
                label: const Text('Create Android'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _Section extends StatelessWidget {
  const _Section({required this.title, required this.child});

  final String title;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(title, style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 14),
            child,
          ],
        ),
      ),
    );
  }
}

class _VersionTile extends StatelessWidget {
  const _VersionTile({
    required this.version,
    required this.selected,
    required this.onTap,
  });

  final LineageVersion version;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(12),
        child: Container(
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: selected ? scheme.primary : scheme.outlineVariant,
              width: selected ? 2 : 1,
            ),
            color: selected ? scheme.primaryContainer.withValues(alpha: 0.35) : null,
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(
                selected
                    ? Icons.radio_button_checked
                    : Icons.radio_button_unchecked,
                color: selected ? scheme.primary : scheme.onSurfaceVariant,
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Wrap(
                      spacing: 8,
                      runSpacing: 4,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        Text(
                          version.label,
                          style: const TextStyle(fontWeight: FontWeight.w600),
                        ),
                        if (version.experimental)
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 8,
                              vertical: 2,
                            ),
                            decoration: BoxDecoration(
                              color: scheme.errorContainer,
                              borderRadius: BorderRadius.circular(12),
                            ),
                            child: Text(
                              'Experimental',
                              style: TextStyle(
                                color: scheme.onErrorContainer,
                                fontSize: 11,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                        if (version.recommended)
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 8,
                              vertical: 2,
                            ),
                            decoration: BoxDecoration(
                              color: scheme.primary,
                              borderRadius: BorderRadius.circular(12),
                            ),
                            child: Text(
                              'Recommended',
                              style: TextStyle(
                                color: scheme.onPrimary,
                                fontSize: 11,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                      ],
                    ),
                    const SizedBox(height: 4),
                    Text(
                      '${version.arch} • about ${version.sizeMb} MB download',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                    if (version.notes.isNotEmpty) ...[
                      const SizedBox(height: 6),
                      ...version.notes.map(
                        (n) => Padding(
                          padding: const EdgeInsets.only(top: 2),
                          child: Text(
                            '• $n',
                            style: Theme.of(context).textTheme.bodySmall,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ProgressView extends StatelessWidget {
  const _ProgressView({required this.name});

  final String name;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 44),
        child: Column(
          children: [
            const CircularProgressIndicator(),
            const SizedBox(height: 24),
            Text(
              'Creating "$name"…',
              style: Theme.of(context).textTheme.headlineSmall,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 10),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 540),
              child: const Text(
                'Pocketdroid downloads the Android image if needed (about 0.06 to 1.2 GB on first use), sets it up or installs it to the virtual disk, and applies your choices. This can take several minutes. Keep this window open.',
                textAlign: TextAlign.center,
              ),
            ),
            const SizedBox(height: 20),
            const LinearProgressIndicator(),
            const SizedBox(height: 12),
            Text(
              'Please wait. The Android window does not open during setup.',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
              textAlign: TextAlign.center,
            ),
          ],
        ),
      ),
    );
  }
}

class _ResultView extends StatefulWidget {
  const _ResultView({
    required this.result,
    required this.controller,
    required this.onDone,
  });

  final CreateResult result;
  final AppController controller;
  final VoidCallback onDone;

  @override
  State<_ResultView> createState() => _ResultViewState();
}

class _ResultViewState extends State<_ResultView> {
  bool _starting = false;

  Future<void> _start() async {
    setState(() => _starting = true);
    try {
      await widget.controller.start(
        widget.result.instance.name,
        headless: false,
      );
      if (!mounted) return;
      widget.onDone();
    } catch (e) {
      if (!mounted) return;
      setState(() => _starting = false);
      await showErrorDialog(context, e);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final result = widget.result;
    final setup = result.setup;
    final name = result.instance.name;
    final legacy = result.instance.isLegacyIso;
    final String title;
    final String message;
    final IconData icon;
    final Color iconColor;
    if (legacy) {
      if (setup == null) {
        title = '"$name" was created.';
        message =
            'Automatic install was skipped. Start it in a window and choose Installation in the ${result.instance.bootMenuName} boot menu. Then finish the Android first screens once.';
        icon = Icons.info_outline;
        iconColor = scheme.primary;
      } else if (setup.done) {
        title = '"$name" is installed.';
        message = '${setup.message}\n\nStart it any time with the Start button.';
        icon = Icons.check_circle;
        iconColor = scheme.primary;
      } else {
        title = '"$name" was created, but Android was not installed.';
        message =
            '${setup.message}\n\nStart it in a window and install Android by hand, then finish the welcome screen.';
        icon = Icons.warning_amber_rounded;
        iconColor = scheme.error;
      }
    } else if (setup == null) {
      title = '"$name" was created.';
      message =
          'Automatic setup was skipped. Start it in a window and finish the Android welcome screen once, then turn on USB debugging. The Finish setup button on its card can also help.';
      icon = Icons.info_outline;
      iconColor = scheme.primary;
    } else if (setup.done) {
      title = '"$name" is ready.';
      final detail = setup.message.replaceFirst(
        RegExp('^${RegExp.escape(name)} is ready\\.\\s*'),
        '',
      );
      message = detail.isEmpty
          ? 'USB debugging is on and this PC is allowed. Start it any time with the Start button.'
          : '$detail\n\nStart it any time with the Start button.';
      icon = Icons.check_circle;
      iconColor = scheme.primary;
    } else {
      title = '"$name" was created, but setup did not finish.';
      message =
          '${setup.message}\n\nAfter that, tap Finish setup on its card to try the automatic steps again.';
      icon = Icons.warning_amber_rounded;
      iconColor = scheme.error;
    }
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 36),
        child: Column(
          children: [
            Icon(icon, size: 64, color: iconColor),
            const SizedBox(height: 16),
            Text(
              title,
              style: Theme.of(context).textTheme.headlineSmall,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 12),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 580),
              child: Text(message, textAlign: TextAlign.center),
            ),
            const SizedBox(height: 24),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              alignment: WrapAlignment.center,
              children: [
                OutlinedButton(
                  onPressed: _starting ? null : widget.onDone,
                  child: const Text('Back to My Androids'),
                ),
                FilledButton.icon(
                  onPressed: _starting ? null : _start,
                  icon: _starting
                      ? const SizedBox(
                          width: 16,
                          height: 16,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.play_arrow),
                  label: Text(_starting ? 'Starting…' : 'Start Android'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
