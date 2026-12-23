// SPDX-License-Identifier: GPL-3.0-or-later
//! Data models for the data returned by `pocketdroid --json`.

class PocketdroidException implements Exception {
  PocketdroidException(this.message, {this.code, this.fix});

  final String message;
  final String? code;
  final String? fix;

  @override
  String toString() => message;
}

class LineageVersion {
  const LineageVersion({
    required this.id,
    required this.lineage,
    required this.android,
    required this.arch,
    required this.label,
    required this.recommended,
    required this.notes,
    required this.sizeMb,
    required this.source,
    required this.license,
    this.family = 'LineageOS',
    this.experimental = false,
    this.kind = 'disk',
    this.automaticSetup = true,
  });

  final String id;
  final String family;
  final String lineage;
  final String android;
  final String arch;
  final String label;
  final bool recommended;
  final bool experimental;
  final List<String> notes;
  final int sizeMb;
  final String source;
  final String license;
  /// `disk` (UEFI VM image) or `iso` (legacy BIOS ISO install).
  final String kind;
  final bool automaticSetup;

  factory LineageVersion.fromJson(Map<String, dynamic> json) {
    return LineageVersion(
      id: json['id'] as String? ?? '',
      family: json['family'] as String? ?? 'LineageOS',
      lineage: json['lineage'] as String? ?? '',
      android: json['android'] as String? ?? '',
      arch: json['arch'] as String? ?? '',
      label: json['label'] as String? ?? '',
      recommended: json['recommended'] as bool? ?? false,
      experimental: json['experimental'] as bool? ?? false,
      notes: (json['notes'] as List<dynamic>? ?? const [])
          .map((e) => e.toString())
          .toList(growable: false),
      sizeMb: (json['size_mb'] as num?)?.toInt() ?? 0,
      source: json['source'] as String? ?? '',
      license: json['license'] as String? ?? '',
      kind: json['kind'] as String? ?? 'disk',
      automaticSetup: json['automatic_setup'] as bool? ?? true,
    );
  }
}

class HostCheck {
  const HostCheck({
    required this.id,
    required this.title,
    required this.ok,
    required this.detail,
    required this.fix,
    required this.fatal,
  });

  final String id;
  final String title;
  final bool ok;
  final String detail;
  final String? fix;
  final bool fatal;

  factory HostCheck.fromJson(Map<String, dynamic> json) {
    return HostCheck(
      id: json['id'] as String? ?? '',
      title: json['title'] as String? ?? '',
      ok: json['ok'] as bool? ?? false,
      detail: json['detail'] as String? ?? '',
      fix: json['fix'] as String?,
      fatal: json['fatal'] as bool? ?? false,
    );
  }
}

class DoctorReport {
  const DoctorReport({required this.ready, required this.checks});

  final bool ready;
  final List<HostCheck> checks;

  factory DoctorReport.fromJson(Map<String, dynamic> json) {
    return DoctorReport(
      ready: json['ready'] as bool? ?? json['ok'] as bool? ?? false,
      checks: (json['checks'] as List<dynamic>? ?? const [])
          .map((e) => HostCheck.fromJson(e as Map<String, dynamic>))
          .toList(growable: false),
    );
  }
}

class AndroidState {
  const AndroidState({
    required this.adbConnected,
    required this.adbUnauthorized,
    required this.bootCompleted,
    required this.setupRequired,
    required this.androidVersion,
  });

  final bool adbConnected;
  final bool adbUnauthorized;
  final bool bootCompleted;
  final bool setupRequired;
  final String androidVersion;

  static const AndroidState unknown = AndroidState(
    adbConnected: false,
    adbUnauthorized: false,
    bootCompleted: false,
    setupRequired: false,
    androidVersion: '',
  );

  factory AndroidState.fromJson(Map<String, dynamic> json) {
    return AndroidState(
      adbConnected: json['adb_connected'] as bool? ?? false,
      adbUnauthorized: json['adb_unauthorized'] as bool? ?? false,
      bootCompleted: json['boot_completed'] as bool? ?? false,
      setupRequired: json['setup_required'] as bool? ?? false,
      androidVersion: json['android_version'] as String? ?? '',
    );
  }
}

class InstanceInfo {
  const InstanceInfo({
    required this.id,
    required this.name,
    required this.version,
    required this.arch,
    required this.cpus,
    required this.ramMb,
    required this.storageGb,
    required this.gpuMode,
    required this.language,
    required this.theme,
    required this.timezone,
    this.width = 1280,
    this.height = 800,
    this.dpi = 240,
    this.vncPort,
    required this.preSetupDone,
    required this.running,
    required this.paused,
    required this.pid,
    required this.adbPort,
    required this.headless,
    required this.accel,
    this.media = 'disk',
    this.experimental = false,
  });

  final String id;
  final String name;
  final String version;
  final String arch;
  final int cpus;
  final int ramMb;
  final int storageGb;
  final String gpuMode;
  final String language;
  final String theme;
  final String timezone;
  final int width;
  final int height;
  final int dpi;
  final int? vncPort;
  final bool preSetupDone;
  final bool running;
  final bool paused;
  final int? pid;
  final int? adbPort;
  final bool? headless;
  final String? accel;
  /// `disk` for normal LineageOS images, `iso` for old Android-x86 images.
  final String media;
  final bool experimental;

  bool get isLegacyIso => media == 'iso';

  /// Bliss OS images (Android 11-13) use the legacy BIOS installer too.
  bool get isBliss => version.startsWith('bliss-');

  /// LineageOS TV images use the BlissOS graphical installer and install by hand.
  bool get isTv => version.startsWith('lineage-tv-');

  /// Boot menu name shown in manual-install help text.
  String get bootMenuName => isBliss
      ? 'BlissOS'
      : isTv
      ? 'LineageOS TV'
      : 'Android-x86';

  /// Screen text on the instance card for legacy ISO images.
  String get legacyScreenText => isBliss
      ? 'Bliss OS $width×$height'
      : isTv
      ? 'LineageOS TV $width×$height'
      : 'Old image 800×600';

  /// The 4.4 and 5.1 Android-x86 ISOs are 32-bit x86 images even though QEMU x86_64 runs them.
  String get archName {
    if (version == 'android-x86-4.4' || version == 'android-x86-5.1') {
      return '32-bit';
    }
    return arch;
  }

  String get versionName {
    if (version.startsWith('lineage-tv-')) {
      return 'LineageOS TV ${version.substring('lineage-tv-'.length)}';
    }
    if (version.startsWith('lineage-')) {
      return 'LineageOS ${version.substring('lineage-'.length)}';
    }
    if (version.startsWith('bliss-')) {
      return 'Bliss OS ${version.substring('bliss-'.length)}';
    }
    if (version.startsWith('android-x86-')) {
      return 'Android-x86 ${version.substring('android-x86-'.length)}';
    }
    if (version.startsWith('cm-x86-')) {
      return 'CM-x86 ${version.substring('cm-x86-'.length)}';
    }
    return version;
  }

  bool get isRunning => running;
  bool get isPaused => running && paused;
  bool get isStopped => !running;
  bool get isHeadless => headless == true;
  bool get isFramed => vncPort != null;

  /// `phone`, `tablet` or `desktop`, from the screen shape.
  String get screenKind {
    if (height > width) return width <= 900 ? 'phone' : 'tablet';
    return 'desktop';
  }

  String get screenName {
    switch (screenKind) {
      case 'phone':
        return 'Phone';
      case 'tablet':
        return 'Tablet';
      default:
        return 'Desktop';
    }
  }

  factory InstanceInfo.fromJson(Map<String, dynamic> json) {
    return InstanceInfo(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      version: json['version'] as String? ?? '',
      arch: json['arch'] as String? ?? '',
      cpus: (json['cpus'] as num?)?.toInt() ?? 0,
      ramMb: (json['ram_mb'] as num?)?.toInt() ?? 0,
      storageGb: (json['storage_gb'] as num?)?.toInt() ?? 0,
      gpuMode: json['gpu_mode'] as String? ?? 'auto',
      language: json['language'] as String? ?? '',
      theme: json['theme'] as String? ?? '',
      timezone: json['timezone'] as String? ?? '',
      width: (json['width'] as num?)?.toInt() ?? 1280,
      height: (json['height'] as num?)?.toInt() ?? 800,
      dpi: (json['dpi'] as num?)?.toInt() ?? 240,
      vncPort: (json['vnc_port'] as num?)?.toInt(),
      preSetupDone: json['pre_setup_done'] as bool? ?? false,
      running: json['running'] as bool? ?? false,
      paused: json['paused'] as bool? ?? false,
      pid: (json['pid'] as num?)?.toInt(),
      adbPort: (json['adb_port'] as num?)?.toInt(),
      headless: json['headless'] as bool?,
      accel: json['accel'] as String?,
      media: json['media'] as String? ?? 'disk',
      experimental: json['experimental'] as bool? ?? false,
    );
  }
}

class InstanceStatus {
  const InstanceStatus({required this.instance, this.android});

  final InstanceInfo instance;
  final AndroidState? android;

  factory InstanceStatus.fromJson(Map<String, dynamic> json) {
    final instanceJson = json['instance'];
    final androidJson = json['android'];
    return InstanceStatus(
      instance: InstanceInfo.fromJson(instanceJson as Map<String, dynamic>),
      android: androidJson is Map<String, dynamic>
          ? AndroidState.fromJson(androidJson)
          : null,
    );
  }
}

class SetupOutcome {
  const SetupOutcome({required this.done, required this.message});

  final bool done;
  final String message;

  factory SetupOutcome.fromJson(Map<String, dynamic> json) {
    return SetupOutcome(
      done: json['done'] as bool? ?? false,
      message: json['message'] as String? ?? '',
    );
  }
}

class CreateResult {
  const CreateResult({required this.instance, this.setup});

  final InstanceInfo instance;
  final SetupOutcome? setup;

  factory CreateResult.fromJson(Map<String, dynamic> json) {
    final instanceJson = json['instance'];
    final setupJson = json['setup'];
    return CreateResult(
      instance: InstanceInfo.fromJson(instanceJson as Map<String, dynamic>),
      setup: setupJson is Map<String, dynamic>
          ? SetupOutcome.fromJson(setupJson)
          : null,
    );
  }
}

class InstalledApp {
  const InstalledApp({required this.package});

  final String package;

  factory InstalledApp.fromJson(Map<String, dynamic> json) {
    return InstalledApp(package: json['package'] as String? ?? '');
  }
}

class LinkStatus {
  const LinkStatus({
    required this.protocol,
    required this.app,
    required this.android,
    required this.sdk,
    required this.notificationAccess,
    required this.usageAccess,
  });

  final int protocol;
  final String app;
  final String android;
  final int sdk;
  final bool notificationAccess;
  final bool usageAccess;

  factory LinkStatus.fromJson(Map<String, dynamic> json) {
    return LinkStatus(
      protocol: (json['protocol'] as num?)?.toInt() ?? 0,
      app: json['app'] as String? ?? '',
      android: json['android'] as String? ?? '',
      sdk: (json['sdk'] as num?)?.toInt() ?? 0,
      notificationAccess: json['notificationAccess'] as bool? ?? false,
      usageAccess: json['usageAccess'] as bool? ?? false,
    );
  }
}

class LinkNotification {
  const LinkNotification({
    required this.key,
    required this.package,
    required this.title,
    required this.text,
    required this.postedAt,
  });

  final String key;
  final String package;
  final String title;
  final String text;
  final int postedAt;

  factory LinkNotification.fromJson(Map<String, dynamic> json) {
    return LinkNotification(
      key: json['key'] as String? ?? '',
      package: json['package'] as String? ?? '',
      title: json['title'] as String? ?? '',
      text: json['text'] as String? ?? '',
      postedAt: (json['postedAt'] as num?)?.toInt() ?? 0,
    );
  }
}

class AddonInfo {
  const AddonInfo({
    required this.id,
    required this.name,
    required this.summary,
    required this.warning,
    required this.installed,
    required this.state,
    required this.detail,
    required this.creationOnly,
    required this.installSteps,
    required this.removeSteps,
    this.supported = true,
    this.supportNote = '',
  });

  final String id;
  final String name;
  final String summary;
  final String warning;
  final bool installed;
  final String state;
  final String detail;
  final bool creationOnly;
  final bool supported;
  final String supportNote;
  final List<String> installSteps;
  final List<String> removeSteps;

  factory AddonInfo.fromJson(Map<String, dynamic> json) {
    List<String> strings(Object? value) {
      return (value as List<dynamic>? ?? const [])
          .map((e) => e.toString())
          .toList(growable: false);
    }

    return AddonInfo(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      summary: json['summary'] as String? ?? '',
      warning: json['warning'] as String? ?? '',
      installed: json['installed'] as bool? ?? false,
      state: json['state'] as String? ?? 'not_installed',
      detail: json['detail'] as String? ?? '',
      creationOnly: json['creation_only'] as bool? ?? false,
      supported: json['supported'] as bool? ?? true,
      supportNote: json['support_note'] as String? ?? '',
      installSteps: strings(json['install_steps']),
      removeSteps: strings(json['remove_steps']),
    );
  }
}

class PocketdroidInfo {
  const PocketdroidInfo({
    required this.version,
    required this.dataDir,
    required this.configDir,
    required this.instancesDir,
    required this.cacheDir,
    required this.logsDir,
    required this.backend,
  });

  final String version;
  final String dataDir;
  final String configDir;
  final String instancesDir;
  final String cacheDir;
  final String logsDir;
  final String backend;

  factory PocketdroidInfo.fromJson(Map<String, dynamic> json) {
    return PocketdroidInfo(
      version: json['version'] as String? ?? '',
      dataDir: json['data_dir'] as String? ?? '',
      configDir: json['config_dir'] as String? ?? '',
      instancesDir: json['instances_dir'] as String? ?? '',
      cacheDir: json['cache_dir'] as String? ?? '',
      logsDir: json['logs_dir'] as String? ?? '',
      backend: json['backend'] as String? ?? '',
    );
  }
}

class CreateOptions {
  const CreateOptions({
    required this.name,
    required this.versionId,
    required this.language,
    required this.theme,
    required this.timezone,
    this.arch,
    this.cpus,
    this.ramMb,
    this.storageGb,
    this.gpuMode,
    this.display = 'desktop',
    this.noSetup = false,
  });

  final String name;
  final String versionId;
  final String language;
  final String theme;
  final String timezone;
  final String? arch;
  final int? cpus;
  final int? ramMb;
  final int? storageGb;
  final String? gpuMode;
  final String display;
  final bool noSetup;
}
