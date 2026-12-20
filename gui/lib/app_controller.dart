// SPDX-License-Identifier: GPL-3.0-or-later
//! App state shared by the screens.

import 'package:flutter/foundation.dart';

import 'models.dart';
import 'pocketdroid_cli.dart';
import 'prefs.dart';

class AppController extends ChangeNotifier {
  AppController({
    required this.service,
    required this.prefsStore,
    AppPrefs initialPrefs = const AppPrefs(),
    this.onNotify,
  }) : _prefs = initialPrefs;

  final PocketdroidService service;
  final AppPrefsStore prefsStore;

  /// Called for desktop notifications about instance state changes.
  final void Function(String title, String body)? onNotify;

  AppPrefs _prefs;
  AppPrefs get prefs => _prefs;

  PocketdroidInfo? _info;
  PocketdroidInfo? get info => _info;

  List<LineageVersion> _versions = const [];
  List<LineageVersion> get versions => _versions;

  DoctorReport? _doctor;
  DoctorReport? get doctor => _doctor;

  List<InstanceInfo> _instances = const [];
  List<InstanceInfo> get instances => _instances;

  bool _loading = false;
  bool get loading => _loading;

  bool _busy = false;
  bool get busy => _busy;

  String? _error;
  String? get error => _error;

  bool _initialized = false;
  bool get initialized => _initialized;

  Future<void> initialize() async {
    if (_loading) return;
    _loading = true;
    _error = null;
    notifyListeners();
    _prefs = await prefsStore.load();
    try {
      final results = await Future.wait([
        service.info(),
        service.versions(),
        service.doctor(),
        service.listInstances(),
      ]);
      _info = results[0] as PocketdroidInfo;
      _versions = results[1] as List<LineageVersion>;
      _doctor = results[2] as DoctorReport;
      _instances = results[3] as List<InstanceInfo>;
      _error = null;
    } catch (e) {
      _error = _messageFor(e);
    } finally {
      _loading = false;
      _initialized = true;
      notifyListeners();
    }
  }

  Future<void> refreshAll() async {
    try {
      final results = await Future.wait([
        service.doctor(),
        service.listInstances(),
      ]);
      _doctor = results[0] as DoctorReport;
      _instances = results[1] as List<InstanceInfo>;
      _error = null;
    } catch (e) {
      _error = _messageFor(e);
    }
    notifyListeners();
  }

  Future<void> refreshInstances() async {
    try {
      _instances = await service.listInstances();
      _error = null;
    } catch (e) {
      _error = _messageFor(e);
    }
    notifyListeners();
  }

  Future<void> refreshDoctor() async {
    try {
      _doctor = await service.doctor();
      _error = null;
    } catch (e) {
      _error = _messageFor(e);
    }
    notifyListeners();
  }

  Future<CreateResult> create(CreateOptions options) async {
    _setBusy(true);
    try {
      final result = await service.create(options);
      await refreshInstances();
      return result;
    } finally {
      _setBusy(false);
    }
  }

  Future<SetupOutcome> runSetup(String name) async {
    _setBusy(true);
    try {
      final outcome = await service.setup(name);
      await refreshInstances();
      return outcome;
    } finally {
      _setBusy(false);
    }
  }

  Future<InstanceInfo> start(
    String name, {
    bool headless = false,
    bool framed = false,
  }) async {
    _setBusy(true);
    try {
      final info = await service.start(name, headless: headless, framed: framed);
      await refreshInstances();
      onNotify?.call('Android started', '${info.name} is running.');
      return info;
    } finally {
      _setBusy(false);
    }
  }

  Future<void> stop(String name) async {
    _setBusy(true);
    try {
      await service.stop(name);
      await refreshInstances();
      onNotify?.call('Android stopped', '$name stopped.');
    } finally {
      _setBusy(false);
    }
  }

  Future<void> pause(String name) async {
    _setBusy(true);
    try {
      await service.pause(name);
      await refreshInstances();
    } finally {
      _setBusy(false);
    }
  }

  Future<void> resume(String name) async {
    _setBusy(true);
    try {
      await service.resume(name);
      await refreshInstances();
    } finally {
      _setBusy(false);
    }
  }

  Future<void> delete(String name) async {
    _setBusy(true);
    try {
      await service.delete(name);
      await refreshInstances();
    } finally {
      _setBusy(false);
    }
  }

  Future<void> clone(String name, String newName) async {
    _setBusy(true);
    try {
      await service.clone(name, newName);
      await refreshInstances();
    } finally {
      _setBusy(false);
    }
  }

  Future<void> rename(String name, String newName) async {
    _setBusy(true);
    try {
      await service.rename(name, newName);
      await refreshInstances();
    } finally {
      _setBusy(false);
    }
  }

  Future<List<InstalledApp>> listApps(String name) async {
    return service.apps(name);
  }

  Future<void> launchApp(String name, String package) async {
    _setBusy(true);
    try {
      await service.launchApp(name, package);
    } finally {
      _setBusy(false);
    }
  }

  Future<void> openAppWindow(String name, String package) async {
    _setBusy(true);
    try {
      await service.openAppWindow(name, package);
    } finally {
      _setBusy(false);
    }
  }

  Future<void> uninstallApp(String name, String package) async {
    _setBusy(true);
    try {
      await service.uninstallApp(name, package);
    } finally {
      _setBusy(false);
    }
  }

  Future<void> installApk(String name, String path) async {
    _setBusy(true);
    try {
      await service.installApk(name, path);
    } finally {
      _setBusy(false);
    }
  }

  Future<void> installLink(String name) async {
    _setBusy(true);
    try {
      await service.installLink(name);
    } finally {
      _setBusy(false);
    }
  }

  Future<void> startLink(String name) async {
    _setBusy(true);
    try {
      await service.startLink(name);
    } finally {
      _setBusy(false);
    }
  }

  Future<LinkStatus> linkStatus(String name) async {
    return service.linkStatus(name);
  }

  Future<List<LinkNotification>> linkNotifications(
    String name, {
    int limit = 20,
  }) async {
    return service.linkNotifications(name, limit: limit);
  }

  Future<String?> linkForeground(String name) async {
    return service.linkForeground(name);
  }

  Future<List<AddonInfo>> listAddons(String name) async {
    return service.addons(name);
  }

  Future<void> updatePrefs(AppPrefs newPrefs) async {
    _prefs = newPrefs;
    notifyListeners();
    await prefsStore.save(newPrefs);
  }

  void _setBusy(bool value) {
    _busy = value;
    notifyListeners();
  }

  String _messageFor(Object error) {
    if (error is PocketdroidException) return error.message;
    return 'Something went wrong: $error';
  }
}
