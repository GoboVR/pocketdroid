// SPDX-License-Identifier: GPL-3.0-or-later
//! Access to the Pocketdroid Rust core through the `pocketdroid --json` CLI.
//!
//! The CLI is the same core the command line uses, so the GUI and CLI behave the
//! same. This small adapter keeps the GUI service layer replaceable (for example
//! by flutter_rust_bridge later).

import 'dart:convert';
import 'dart:io';

import 'models.dart';

/// Runs a command and returns its exit code, output and error text.
typedef ProcessRunner = Future<ProcessResult> Function(
  String executable,
  List<String> arguments,
);

abstract class PocketdroidService {
  Future<PocketdroidInfo> info();
  Future<List<LineageVersion>> versions();
  Future<DoctorReport> doctor();
  Future<List<InstanceInfo>> listInstances();
  Future<InstanceStatus> status(String name);
  Future<CreateResult> create(CreateOptions options);
  Future<SetupOutcome> setup(String name);
  Future<InstanceInfo> start(
    String name, {
    bool headless = false,
    bool framed = false,
  });
  Future<void> stop(String name);
  Future<void> pause(String name);
  Future<void> resume(String name);
  Future<void> delete(String name);
  Future<InstanceInfo> clone(String name, String newName);
  Future<InstanceInfo> rename(String name, String newName);
  Future<List<InstalledApp>> apps(String name);
  Future<void> launchApp(String name, String package);
  Future<void> openAppWindow(String name, String package);
  Future<void> uninstallApp(String name, String package);
  Future<void> installApk(String name, String path);
  Future<void> installLink(String name);
  Future<void> startLink(String name);
  Future<LinkStatus> linkStatus(String name);
  Future<List<LinkNotification>> linkNotifications(String name, {int limit = 20});
  Future<String?> linkForeground(String name);
  Future<List<AddonInfo>> addons(String name);
}

class PocketdroidCli implements PocketdroidService {
  PocketdroidCli({String? executable, ProcessRunner? runner})
    : executable = executable ?? defaultExecutablePath(),
      _runner = runner ?? _runProcess;

  final String executable;
  final ProcessRunner _runner;

  static Future<ProcessResult> _runProcess(
    String executable,
    List<String> arguments,
  ) {
    return Process.run(executable, arguments, runInShell: false);
  }

  /// Find the `pocketdroid` program: `POCKETDROID_CLI`, next to this app, or PATH.
  static String defaultExecutablePath() {
    final override = Platform.environment['POCKETDROID_CLI'];
    if (override != null && override.trim().isNotEmpty) {
      return override.trim();
    }
    final exeName = Platform.isWindows ? 'pocketdroid.exe' : 'pocketdroid';
    final appDir = File(Platform.resolvedExecutable).parent;
    final candidates = <File>[
      File('${appDir.path}${Platform.pathSeparator}$exeName'),
      File('${appDir.parent.path}${Platform.pathSeparator}$exeName'),
      File(
        '${appDir.parent.parent.path}${Platform.pathSeparator}$exeName',
      ),
    ];
    for (final candidate in candidates) {
      if (candidate.existsSync()) return candidate.path;
    }
    return exeName;
  }

  Future<Map<String, dynamic>> _runJson(
    List<String> args, {
    bool allowNotOk = false,
  }) async {
    final ProcessResult result;
    try {
      result = await _runner(executable, [...args, '--json']);
    } on ProcessException {
      throw PocketdroidException(
        'Pocketdroid could not start its core program ($executable).',
        fix:
            'Put the pocketdroid program next to this app, or set POCKETDROID_CLI to its full path.',
      );
    }
    final stdoutText = _text(result.stdout);
    final stderrText = _text(result.stderr);

    Map<String, dynamic>? json;
    final trimmed = stdoutText.trim();
    if (trimmed.isNotEmpty) {
      try {
        final decoded = jsonDecode(trimmed);
        if (decoded is Map<String, dynamic>) json = decoded;
      } on FormatException {
        json = null;
      }
    }

    if (json != null && json['ok'] == false && json['error'] is Map) {
      final err = json['error'] as Map<String, dynamic>;
      throw PocketdroidException(
        err['message'] as String? ?? 'Pocketdroid reported an error.',
        code: err['code'] as String?,
        fix: err['fix'] as String?,
      );
    }
    if (result.exitCode != 0 && !allowNotOk) {
      final detail = trimmed.isNotEmpty ? trimmed : stderrText.trim();
      throw PocketdroidException(
        'Pocketdroid could not finish that step.',
        fix: detail.isNotEmpty ? detail : null,
      );
    }
    if (json == null) {
      throw PocketdroidException(
        'Pocketdroid gave an answer that the app could not read.',
      );
    }
    if (json['ok'] == false && !allowNotOk) {
      throw PocketdroidException('Pocketdroid could not finish that step.');
    }
    return json;
  }

  static String _text(Object? value) {
    if (value == null) return '';
    if (value is String) return value;
    if (value is List<int>) return utf8.decode(value, allowMalformed: true);
    return value.toString();
  }

  @override
  Future<PocketdroidInfo> info() async {
    return PocketdroidInfo.fromJson(await _runJson(['info']));
  }

  @override
  Future<List<LineageVersion>> versions() async {
    final json = await _runJson(['versions']);
    return (json['versions'] as List<dynamic>? ?? const [])
        .map((e) => LineageVersion.fromJson(e as Map<String, dynamic>))
        .toList(growable: false);
  }

  @override
  Future<DoctorReport> doctor() async {
    return DoctorReport.fromJson(await _runJson(['doctor'], allowNotOk: true));
  }

  @override
  Future<List<InstanceInfo>> listInstances() async {
    final json = await _runJson(['list']);
    return (json['instances'] as List<dynamic>? ?? const [])
        .map((e) => InstanceInfo.fromJson(e as Map<String, dynamic>))
        .toList(growable: false);
  }

  @override
  Future<InstanceStatus> status(String name) async {
    return InstanceStatus.fromJson(await _runJson(['status', name]));
  }

  @override
  Future<CreateResult> create(CreateOptions options) async {
    final args = <String>[
      'create',
      options.name,
      '--version',
      options.versionId,
      '--language',
      options.language,
      '--theme',
      options.theme,
      '--timezone',
      options.timezone,
    ];
    if (options.arch != null && options.arch!.isNotEmpty) {
      args.addAll(['--arch', options.arch!]);
    }
    if (options.cpus != null) args.addAll(['--cpus', '${options.cpus}']);
    if (options.ramMb != null) args.addAll(['--ram', '${options.ramMb}']);
    if (options.storageGb != null) {
      args.addAll(['--storage', '${options.storageGb}']);
    }
    if (options.gpuMode != null && options.gpuMode!.isNotEmpty) {
      args.addAll(['--gpu', options.gpuMode!]);
    }
    if (options.display.isNotEmpty) args.addAll(['--display', options.display]);
    if (options.noSetup) args.add('--no-setup');
    return CreateResult.fromJson(await _runJson(args));
  }

  @override
  Future<SetupOutcome> setup(String name) async {
    final json = await _runJson(['setup', name]);
    final setup = json['setup'];
    if (setup is Map<String, dynamic>) return SetupOutcome.fromJson(setup);
    return const SetupOutcome(done: false, message: 'Setup did not finish.');
  }

  @override
  Future<InstanceInfo> start(
    String name, {
    bool headless = false,
    bool framed = false,
  }) async {
    final args = <String>[
      'start',
      name,
      if (headless) '--headless',
      if (framed) '--framed',
    ];
    final json = await _runJson(args);
    return InstanceInfo.fromJson(json['instance'] as Map<String, dynamic>);
  }

  @override
  Future<void> stop(String name) async {
    await _runJson(['stop', name]);
  }

  @override
  Future<void> pause(String name) async {
    await _runJson(['pause', name]);
  }

  @override
  Future<void> resume(String name) async {
    await _runJson(['resume', name]);
  }

  @override
  Future<void> delete(String name) async {
    await _runJson(['delete', name, '--force']);
  }

  @override
  Future<InstanceInfo> clone(String name, String newName) async {
    final json = await _runJson(['clone', name, newName]);
    return InstanceInfo.fromJson(json['instance'] as Map<String, dynamic>);
  }

  @override
  Future<InstanceInfo> rename(String name, String newName) async {
    final json = await _runJson(['rename', name, newName]);
    return InstanceInfo.fromJson(json['instance'] as Map<String, dynamic>);
  }

  @override
  Future<List<InstalledApp>> apps(String name) async {
    final json = await _runJson(['apps', name]);
    return (json['apps'] as List<dynamic>? ?? const [])
        .map((e) => InstalledApp.fromJson(e as Map<String, dynamic>))
        .toList(growable: false);
  }

  @override
  Future<void> launchApp(String name, String package) async {
    await _runJson(['launch', name, package]);
  }

  @override
  Future<void> openAppWindow(String name, String package) async {
    await _runJson(['app-window', name, package]);
  }

  @override
  Future<void> uninstallApp(String name, String package) async {
    await _runJson(['uninstall', name, package, '--yes']);
  }

  @override
  Future<void> installApk(String name, String path) async {
    await _runJson(['install', name, path]);
  }

  @override
  Future<void> installLink(String name) async {
    await _runJson(['link', name, 'install']);
  }

  @override
  Future<void> startLink(String name) async {
    await _runJson(['link', name, 'start']);
  }

  @override
  Future<LinkStatus> linkStatus(String name) async {
    final json = await _runJson(['link', name, 'status']);
    final status = json['status'];
    if (status is Map<String, dynamic>) return LinkStatus.fromJson(status);
    throw PocketdroidException(
      'Pocketdroid Link gave an answer that the app could not read.',
    );
  }

  @override
  Future<List<LinkNotification>> linkNotifications(
    String name, {
    int limit = 20,
  }) async {
    final json = await _runJson([
      'link',
      name,
      'notifications',
      '--limit',
      '$limit',
    ]);
    return (json['notifications'] as List<dynamic>? ?? const [])
        .map((e) => LinkNotification.fromJson(e as Map<String, dynamic>))
        .toList(growable: false);
  }

  @override
  Future<String?> linkForeground(String name) async {
    final json = await _runJson(['link', name, 'foreground']);
    final package = json['package'];
    return package is String ? package : null;
  }

  @override
  Future<List<AddonInfo>> addons(String name) async {
    final json = await _runJson(['addons', name]);
    return (json['addons'] as List<dynamic>? ?? const [])
        .map((e) => AddonInfo.fromJson(e as Map<String, dynamic>))
        .toList(growable: false);
  }
}
