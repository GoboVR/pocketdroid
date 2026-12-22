// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget tests for the main screens.

import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/app_controller.dart';
import 'package:pocketdroid_gui/main.dart';
import 'package:pocketdroid_gui/models.dart';
import 'package:pocketdroid_gui/pocketdroid_cli.dart';
import 'package:pocketdroid_gui/prefs.dart';

class FakeService implements PocketdroidService {
  FakeService() {
    infoValue = const PocketdroidInfo(
      version: '1.0.0',
      dataDir: '/data/pocketdroid',
      configDir: '/data/pocketdroid',
      instancesDir: '/data/pocketdroid/instances',
      cacheDir: '/data/pocketdroid/cache',
      logsDir: '/data/pocketdroid/logs',
      backend: 'qemu',
    );
    versionsValue = const [
      LineageVersion(
        id: 'lineage-24.0',
        lineage: '24.0',
        android: '17',
        arch: 'x86_64',
        label: 'LineageOS 24.0',
        recommended: true,
        notes: ['Newest version'],
        sizeMb: 1200,
        source: 'test',
        license: 'GPL-3.0',
      ),
      LineageVersion(
        id: 'lineage-23.2',
        lineage: '23.2',
        android: '16',
        arch: 'x86_64',
        label: 'LineageOS 23.2',
        recommended: false,
        notes: [],
        sizeMb: 1100,
        source: 'test',
        license: 'GPL-3.0',
      ),
    ];
    doctorValue = const DoctorReport(
      ready: true,
      checks: [
        HostCheck(
          id: 'qemu',
          title: 'Virtual machine engine (QEMU)',
          ok: true,
          detail: 'QEMU is installed.',
          fix: null,
          fatal: true,
        ),
      ],
    );
  }

  late PocketdroidInfo infoValue;
  late List<LineageVersion> versionsValue;
  late DoctorReport doctorValue;
  List<InstanceInfo> instancesValue = [];
  List<InstalledApp> appsValue = [];
  List<AddonInfo> addonsValue = [];
  String? lastLaunched;
  String? lastAppWindow;
  String? lastUninstalled;
  String? lastApkPath;
  String? lastLinkInstalled;
  String? lastLinkStarted;
  LinkStatus linkStatusValue = const LinkStatus(
    protocol: 1,
    app: '1.0.0',
    android: '13',
    sdk: 33,
    notificationAccess: true,
    usageAccess: true,
  );
  List<LinkNotification> linkNotificationsValue = const [
    LinkNotification(
      key: 'k1',
      package: 'org.fdroid.fdroid',
      title: 'F-Droid',
      text: 'Updates ready',
      postedAt: 1,
    ),
  ];
  String? linkForegroundValue = 'org.fdroid.fdroid';
  CreateOptions? lastCreate;
  String? lastSetup;
  String? lastDeleted;
  SetupOutcome setupResult = const SetupOutcome(
    done: true,
    message: 'USB debugging is on and this PC is allowed.',
  );

  @override
  Future<PocketdroidInfo> info() async => infoValue;

  @override
  Future<List<LineageVersion>> versions() async => versionsValue;

  @override
  Future<DoctorReport> doctor() async => doctorValue;

  @override
  Future<List<InstanceInfo>> listInstances() async =>
      List.of(instancesValue);

  @override
  Future<InstanceStatus> status(String name) async {
    final i = instancesValue.firstWhere((e) => e.name == name);
    return InstanceStatus(
      instance: i,
      android: AndroidState.unknown,
    );
  }

  @override
  Future<CreateResult> create(CreateOptions options) async {
    lastCreate = options;
    final instance = InstanceInfo(
      id: 'new-id',
      name: options.name,
      version: options.versionId,
      arch: options.arch ?? 'x86_64',
      cpus: options.cpus ?? 2,
      ramMb: options.ramMb ?? 3072,
      storageGb: options.storageGb ?? 16,
      gpuMode: options.gpuMode ?? 'auto',
      language: options.language,
      theme: options.theme,
      timezone: options.timezone,
      preSetupDone: !options.noSetup,
      running: false,
      paused: false,
      pid: null,
      adbPort: null,
      headless: null,
      accel: null,
    );
    instancesValue = [...instancesValue, instance];
    return CreateResult(
      instance: instance,
      setup: options.noSetup
          ? null
          : const SetupOutcome(
              done: true,
              message: 'USB debugging is on and this PC is allowed.',
            ),
    );
  }

  @override
  Future<SetupOutcome> setup(String name) async {
    lastSetup = name;
    return setupResult;
  }

  @override
  Future<InstanceInfo> start(
    String name, {
    bool headless = false,
    bool framed = false,
  }) async {
    return _update(
      name,
      (i) => _copy(
        i,
        running: true,
        headless: headless || framed,
        vncPort: framed ? 5901 : null,
      ),
    );
  }

  @override
  Future<void> stop(String name) async {
    _update(name, (i) => _copy(i, running: false, paused: false, vncPort: null));
  }

  @override
  Future<void> pause(String name) async {
    _update(name, (i) => _copy(i, running: true, paused: true));
  }

  @override
  Future<void> resume(String name) async {
    _update(name, (i) => _copy(i, running: true, paused: false));
  }

  @override
  Future<void> delete(String name) async {
    lastDeleted = name;
    instancesValue = instancesValue.where((i) => i.name != name).toList();
  }

  @override
  Future<InstanceInfo> clone(String name, String newName) async {
    final original = instancesValue.firstWhere((i) => i.name == name);
    final copy = _copy(original, name: newName, id: 'copy-id');
    instancesValue = [...instancesValue, copy];
    return copy;
  }

  @override
  Future<InstanceInfo> rename(String name, String newName) async {
    return _update(name, (i) => _copy(i, name: newName));
  }

  @override
  Future<List<InstalledApp>> apps(String name) async => List.of(appsValue);

  @override
  Future<void> launchApp(String name, String package) async {
    lastLaunched = package;
  }

  @override
  Future<void> openAppWindow(String name, String package) async {
    lastAppWindow = '$name/$package';
  }

  @override
  Future<void> uninstallApp(String name, String package) async {
    lastUninstalled = package;
    appsValue = appsValue.where((a) => a.package != package).toList();
  }

  @override
  Future<void> installApk(String name, String path) async {
    lastApkPath = path;
  }

  @override
  Future<void> installLink(String name) async {
    lastLinkInstalled = name;
  }

  @override
  Future<void> startLink(String name) async {
    lastLinkStarted = name;
  }

  @override
  Future<LinkStatus> linkStatus(String name) async => linkStatusValue;

  @override
  Future<List<LinkNotification>> linkNotifications(
    String name, {
    int limit = 20,
  }) async => List.of(linkNotificationsValue);

  @override
  Future<String?> linkForeground(String name) async => linkForegroundValue;

  @override
  Future<List<AddonInfo>> addons(String name) async => List.of(addonsValue);

  InstanceInfo _update(
    String name,
    InstanceInfo Function(InstanceInfo) change,
  ) {
    late InstanceInfo updated;
    instancesValue = instancesValue.map((i) {
      if (i.name != name) return i;
      updated = change(i);
      return updated;
    }).toList();
    return updated;
  }
}

InstanceInfo makeInstance({
  String name = 'Work',
  String version = 'lineage-24.0',
  String media = 'disk',
  bool experimental = false,
  bool running = false,
  bool paused = false,
  bool preSetupDone = true,
}) {
  return InstanceInfo(
    id: 'id-$name',
    name: name,
    version: version,
    arch: 'x86_64',
    cpus: 2,
    ramMb: 3072,
    storageGb: 16,
    gpuMode: 'auto',
    language: 'de-DE',
    theme: 'light',
    timezone: 'Europe/Berlin',
    preSetupDone: preSetupDone,
    running: running,
    paused: paused,
    pid: running ? 123 : null,
    adbPort: running ? 5555 : null,
    headless: running ? false : null,
    accel: running ? 'whpx' : null,
    media: media,
    experimental: experimental,
  );
}

InstanceInfo _copy(
  InstanceInfo i, {
  String? id,
  String? name,
  bool? running,
  bool? paused,
  bool? headless,
  int? vncPort,
}) {
  return InstanceInfo(
    id: id ?? i.id,
    name: name ?? i.name,
    version: i.version,
    arch: i.arch,
    cpus: i.cpus,
    ramMb: i.ramMb,
    storageGb: i.storageGb,
    gpuMode: i.gpuMode,
    language: i.language,
    theme: i.theme,
    timezone: i.timezone,
    width: i.width,
    height: i.height,
    dpi: i.dpi,
    vncPort: vncPort ?? (running == false ? null : i.vncPort),
    preSetupDone: i.preSetupDone,
    running: running ?? i.running,
    paused: paused ?? i.paused,
    pid: i.pid,
    adbPort: i.adbPort,
    headless: headless ?? i.headless,
    accel: i.accel,
  );
}

AppPrefsStore tempStore() {
  final dir = Directory.systemTemp.createTempSync('pd_gui_test_');
  addTearDown(() => dir.deleteSync(recursive: true));
  return AppPrefsStore(File('${dir.path}/prefs.json'));
}

Future<void> pumpApp(
  WidgetTester tester,
  FakeService service, {
  AppPrefsStore? store,
}) async {
  final s = store ?? tempStore();
  await tester.pumpWidget(
    PocketdroidApp(service: service, prefsStore: s),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('empty state opens the wizard and creates an Android', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    await pumpApp(tester, service);

    expect(find.text('No Android yet'), findsOneWidget);
    await tester.tap(find.text('Create my first Android'));
    await tester.pumpAndSettle();

    expect(find.text('New Android'), findsOneWidget);
    expect(find.textContaining('LineageOS 24.0'), findsWidgets);

    await tester.enterText(find.byKey(const Key('create-name')), 'Play');
    await tester.enterText(
      find.byKey(const Key('create-language')),
      'fr-FR',
    );
    await tester.enterText(
      find.byKey(const Key('create-timezone')),
      'Europe/Paris',
    );
    final light = find.text('Light');
    await tester.ensureVisible(light);
    await tester.pumpAndSettle();
    await tester.tap(light);
    await tester.pumpAndSettle();
    final submit = find.byKey(const Key('create-submit'));
    await tester.ensureVisible(submit);
    await tester.pumpAndSettle();
    await tester.tap(submit);
    await tester.pumpAndSettle();

    expect(service.lastCreate, isNotNull);
    expect(service.lastCreate!.name, 'Play');
    expect(service.lastCreate!.versionId, 'lineage-24.0');
    expect(service.lastCreate!.language, 'fr-FR');
    expect(service.lastCreate!.timezone, 'Europe/Paris');
    expect(service.lastCreate!.theme, 'light');
    expect(service.lastCreate!.noSetup, isFalse);
    expect(service.lastCreate!.display, 'desktop');
    expect(find.text('"Play" is ready.'), findsOneWidget);
    expect(
      find.text(
        'USB debugging is on and this PC is allowed.\n\nStart it any time with the Start button.',
      ),
      findsOneWidget,
    );

    await tester.tap(find.text('Back to My Androids'));
    await tester.pumpAndSettle();
    expect(find.text('Play'), findsOneWidget);
  });

  testWidgets('wizard shows advanced options only when simple mode is off', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    final store = tempStore();
    await store.save(
      const AppPrefs(simpleMode: false, theme: AppThemeChoice.system),
    );
    await pumpApp(tester, service, store: store);
    await tester.tap(find.text('Create my first Android'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('create-cpus')), findsOneWidget);
    expect(find.byKey(const Key('create-ram')), findsOneWidget);
    expect(find.byKey(const Key('create-gpu')), findsOneWidget);
    expect(find.text('More options'), findsOneWidget);
  });

  testWidgets('instance card actions start, pause, resume and stop', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 1000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance()];
    await pumpApp(tester, service);

    expect(find.text('Work'), findsOneWidget);
    expect(find.text('Stopped'), findsOneWidget);
    expect(find.text('Setup done'), findsOneWidget);

    await tester.tap(find.text('Start'));
    await tester.pumpAndSettle();
    expect(find.text('Running'), findsOneWidget);
    expect(find.text('Stop'), findsOneWidget);

    await tester.tap(find.text('Pause'));
    await tester.pumpAndSettle();
    expect(find.text('Paused'), findsOneWidget);
    expect(find.text('Resume'), findsOneWidget);

    await tester.tap(find.text('Resume'));
    await tester.pumpAndSettle();
    expect(find.text('Running'), findsOneWidget);

    await tester.tap(find.text('Stop'));
    await tester.pumpAndSettle();
    expect(find.text('Stopped'), findsOneWidget);
  });

  testWidgets('delete asks first and then deletes', (tester) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance()];
    await pumpApp(tester, service);

    await tester.tap(find.byTooltip('More actions'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();

    expect(find.text('Delete "Work"?'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(service.lastDeleted, isNull);

    await tester.tap(find.byTooltip('More actions'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete'));
    await tester.pumpAndSettle();
    expect(service.lastDeleted, 'Work');
    expect(find.text('No Android yet'), findsOneWidget);
  });

  testWidgets('finish setup button runs setup for an unfinished instance', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [
      makeInstance(preSetupDone: false),
    ];
    await pumpApp(tester, service);

    expect(find.text('Setup needed'), findsOneWidget);
    await tester.tap(find.text('Finish setup'));
    await tester.pumpAndSettle();
    expect(service.lastSetup, 'Work');
  });

  testWidgets('old image cards show installed, experimental and install states', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [
      makeInstance(
        name: 'Old',
        version: 'android-x86-4.3',
        media: 'iso',
        experimental: true,
        preSetupDone: false,
      ),
      makeInstance(
        name: 'Ready',
        version: 'android-x86-4.4',
        media: 'iso',
        preSetupDone: true,
      ),
    ];
    await pumpApp(tester, service);

    expect(find.text('Experimental'), findsOneWidget);
    expect(find.text('Not installed'), findsOneWidget);
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('Install Android'), findsOneWidget);
    expect(find.text('Old image 800×600'), findsNWidgets(2));
    expect(find.text('Android-x86 4.4 • 32-bit'), findsOneWidget);

    await tester.tap(find.text('Install Android'));
    await tester.pumpAndSettle();
    expect(service.lastSetup, 'Old');
  });

  testWidgets('check PC page shows checks and fix steps', (tester) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.doctorValue = const DoctorReport(
      ready: false,
      checks: [
        HostCheck(
          id: 'accel',
          title: 'Hardware acceleration',
          ok: false,
          detail: 'WHPX is off.',
          fix: 'Turn on Windows Hypervisor Platform.',
          fatal: false,
        ),
      ],
    );
    await pumpApp(tester, service);

    expect(find.textContaining('needs attention'), findsOneWidget);
    await tester.tap(find.text('Check PC').first);
    await tester.pumpAndSettle();
    expect(find.text('Hardware acceleration'), findsOneWidget);
    expect(find.text('WHPX is off.'), findsOneWidget);
    expect(
      find.text('Turn on Windows Hypervisor Platform.'),
      findsOneWidget,
    );
    expect(find.text('WARN'), findsOneWidget);
  });

  testWidgets('apps page lists apps, opens and uninstalls one', (tester) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Work', running: true)];
    service.appsValue = const [
      InstalledApp(package: 'org.fdroid.fdroid'),
      InstalledApp(package: 'com.example.notes'),
    ];
    await pumpApp(tester, service);

    await tester.tap(find.text('Apps').first);
    await tester.pumpAndSettle();
    expect(find.text('org.fdroid.fdroid'), findsOneWidget);
    expect(find.text('com.example.notes'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('app-open-org.fdroid.fdroid')));
    await tester.pumpAndSettle();
    expect(service.lastLaunched, 'org.fdroid.fdroid');

    await tester.tap(
      find.byKey(const ValueKey('app-window-org.fdroid.fdroid')),
    );
    await tester.pumpAndSettle();
    expect(service.lastAppWindow, 'Work/org.fdroid.fdroid');

    await tester.tap(
      find.byKey(const ValueKey('app-uninstall-com.example.notes')),
    );
    await tester.pumpAndSettle();
    expect(find.text('Uninstall com.example.notes?'), findsOneWidget);
    await tester.tap(find.text('Uninstall').last);
    await tester.pumpAndSettle();
    expect(service.lastUninstalled, 'com.example.notes');
    expect(find.text('com.example.notes'), findsNothing);
  });

  testWidgets('apps page shows Pocketdroid Link status and actions', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 1000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Work', running: true)];
    await pumpApp(tester, service);

    await tester.tap(find.text('Apps').first);
    await tester.pumpAndSettle();
    expect(find.text('Pocketdroid Link'), findsOneWidget);
    expect(
      find.text('Version 1.0.0 on Android 13 (API 33).'),
      findsOneWidget,
    );
    expect(find.text('Notification access: Allowed'), findsOneWidget);
    expect(find.text('Usage access: Allowed'), findsOneWidget);

    final install = find.byKey(const Key('link-install'));
    await tester.ensureVisible(install);
    await tester.pumpAndSettle();
    await tester.tap(install);
    await tester.pumpAndSettle();
    expect(service.lastLinkInstalled, 'Work');

    final start = find.byKey(const Key('link-start'));
    await tester.ensureVisible(start);
    await tester.pumpAndSettle();
    await tester.tap(start);
    await tester.pumpAndSettle();
    expect(service.lastLinkStarted, 'Work');

    final notifications = find.byKey(const Key('link-notifications'));
    await tester.ensureVisible(notifications);
    await tester.pumpAndSettle();
    await tester.tap(notifications);
    await tester.pumpAndSettle();
    expect(find.text('Active notifications'), findsOneWidget);
    expect(find.text('F-Droid (org.fdroid.fdroid)'), findsOneWidget);
    expect(find.text('Updates ready'), findsOneWidget);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();

    final foreground = find.byKey(const Key('link-foreground'));
    await tester.ensureVisible(foreground);
    await tester.pumpAndSettle();
    await tester.tap(foreground);
    await tester.pumpAndSettle();
    expect(find.text('Foreground app: org.fdroid.fdroid'), findsOneWidget);
  });

  testWidgets('apps page asks to start a stopped Android', (tester) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Work')];
    await pumpApp(tester, service);

    await tester.tap(find.text('Apps').first);
    await tester.pumpAndSettle();
    expect(
      find.textContaining('Start "Work" first.'),
      findsOneWidget,
    );
  });

  testWidgets('add-ons page shows states and confirms install and remove steps', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 1000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Work', running: true)];
    service.addonsValue = const [
      AddonInfo(
        id: 'gapps',
        name: 'GApps (OpenGApps)',
        summary: 'Google Play services and the Play Store.',
        warning: 'Community package.',
        installed: false,
        state: 'not_installed',
        detail: 'No Google apps were found on this Android.',
        creationOnly: true,
        installSteps: ['Choose GApps when you create an Android.'],
        removeSteps: ['Delete the Android and create a new one.'],
      ),
      AddonInfo(
        id: 'microg',
        name: 'microG',
        summary: 'microG, F-Droid and Aurora Store.',
        warning: 'Creation-time choice.',
        installed: false,
        state: 'not_installed',
        detail: 'No microG services were found on this Android.',
        creationOnly: true,
        installSteps: ['Choose microG when you create an Android.'],
        removeSteps: ['Delete the Android and create a new one.'],
      ),
      AddonInfo(
        id: 'magisk',
        name: 'Magisk',
        summary: 'Root access with Magisk.',
        warning: 'Root gives apps full control of Android.',
        installed: false,
        state: 'not_installed',
        detail: 'Magisk is not installed on this Android.',
        creationOnly: false,
        installSteps: ['Patch the boot image with Magisk.'],
        removeSteps: ['Use Complete Uninstall in the Magisk app.'],
      ),
      AddonInfo(
        id: 'supersu',
        name: 'SuperSU',
        summary: 'Root access with SuperSU.',
        warning:
            'Root gives apps full control of Android. Not recommended for this Android version: Magisk is still maintained and supports it.',
        installed: false,
        state: 'not_installed',
        detail: 'SuperSU is not installed on this Android.',
        creationOnly: false,
        installSteps: ['Sideload SuperSU in recovery.'],
        removeSteps: ['Use Full unroot in the SuperSU app.'],
      ),
    ];
    await pumpApp(tester, service);

    await tester.tap(find.text('Add-ons').first);
    await tester.pumpAndSettle();
    expect(find.text('GApps (OpenGApps)'), findsOneWidget);
    expect(find.text('microG'), findsOneWidget);
    expect(find.text('Magisk'), findsOneWidget);
    expect(find.text('SuperSU'), findsOneWidget);
    expect(find.text('Not installed'), findsNWidgets(4));
    expect(find.text('Creation only'), findsNWidgets(2));
    expect(find.text('Unsupported on this Android Version'), findsNothing);

    final ssInstall = find.byKey(const ValueKey('addon-install-supersu'));
    await tester.ensureVisible(ssInstall);
    await tester.pumpAndSettle();
    await tester.tap(ssInstall);
    await tester.pumpAndSettle();
    expect(find.text('Install SuperSU on "Work"?'), findsOneWidget);
    expect(find.textContaining('Not recommended for this Android version'), findsWidgets);
    expect(find.textContaining('Sideload SuperSU in recovery'), findsOneWidget);
    await tester.tap(find.byKey(const Key('addon-steps-cancel')));
    await tester.pumpAndSettle();
    expect(find.textContaining('Sideload SuperSU in recovery'), findsNothing);

    final gappsRemove = find.byKey(const ValueKey('addon-remove-gapps'));
    await tester.ensureVisible(gappsRemove);
    await tester.pumpAndSettle();
    await tester.tap(gappsRemove);
    await tester.pumpAndSettle();
    expect(find.text('Remove GApps (OpenGApps) on "Work"?'), findsOneWidget);
    expect(find.textContaining('Delete the Android'), findsOneWidget);
    await tester.tap(find.byKey(const Key('addon-steps-copy')));
    await tester.pumpAndSettle();
    expect(find.textContaining('Copied the remove steps'), findsOneWidget);
  });

  testWidgets('add-ons page puts unsupported add-ons in a grayed-out category', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 1000);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Old', running: true)];
    service.addonsValue = const [
      AddonInfo(
        id: 'gapps',
        name: 'GApps (OpenGApps)',
        summary: 'Google Play services and the Play Store.',
        warning: 'OpenGApps warning.',
        installed: true,
        state: 'installed',
        detail: 'Google Play services or the Play Store is present.',
        creationOnly: true,
        installSteps: ['Choose GApps when you create an Android.'],
        removeSteps: ['Delete the Android.'],
      ),
      AddonInfo(
        id: 'magisk',
        name: 'Magisk',
        summary: 'Root access with Magisk.',
        warning: 'Root warning.',
        installed: false,
        state: 'not_installed',
        detail: 'Magisk is not installed on this Android.',
        creationOnly: false,
        supported: false,
        supportNote: 'Magisk needs Android 7.0 or newer. This Android runs Android 4.4.',
        installSteps: ['Patch the boot image with Magisk.'],
        removeSteps: ['Use Complete Uninstall in the Magisk app.'],
      ),
      AddonInfo(
        id: 'supersu',
        name: 'SuperSU',
        summary: 'Root access with SuperSU.',
        warning: 'SuperSU warning.',
        installed: false,
        state: 'not_installed',
        detail: 'SuperSU is not installed on this Android.',
        creationOnly: false,
        supported: true,
        installSteps: ['Sideload SuperSU in recovery.'],
        removeSteps: ['Use Full unroot in the SuperSU app.'],
      ),
    ];
    await pumpApp(tester, service);

    await tester.tap(find.text('Add-ons').first);
    await tester.pumpAndSettle();
    expect(find.text('Unsupported on this Android Version'), findsOneWidget);
    expect(
      find.text('Magisk needs Android 7.0 or newer. This Android runs Android 4.4.'),
      findsOneWidget,
    );
    final install = tester.widget<OutlinedButton>(
      find.byKey(const ValueKey('addon-install-magisk')),
    );
    expect(install.onPressed, isNull);
    final remove = tester.widget<OutlinedButton>(
      find.byKey(const ValueKey('addon-remove-magisk')),
    );
    expect(remove.onPressed, isNull);
    await tester.tap(
      find.byKey(const ValueKey('addon-install-magisk')),
      warnIfMissed: false,
    );
    await tester.pumpAndSettle();
    expect(find.text('Install Magisk on "Old"?'), findsNothing);

    final ssInstall = find.byKey(const ValueKey('addon-install-supersu'));
    await tester.ensureVisible(ssInstall);
    await tester.pumpAndSettle();
    await tester.tap(ssInstall);
    await tester.pumpAndSettle();
    expect(find.text('Install SuperSU on "Old"?'), findsOneWidget);
  });

  testWidgets('add-ons page asks to start a stopped Android', (tester) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    service.instancesValue = [makeInstance(name: 'Work')];
    await pumpApp(tester, service);

    await tester.tap(find.text('Add-ons').first);
    await tester.pumpAndSettle();
    expect(find.textContaining('Start "Work" first.'), findsOneWidget);
  });

  testWidgets('settings toggle simple mode and large text; help is shown', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1200, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);
    final service = FakeService();
    final store = tempStore();
    await pumpApp(tester, service, store: store);

    await tester.tap(find.text('Settings').first);
    await tester.pumpAndSettle();
    expect(find.text('Simple mode'), findsOneWidget);

    await tester.tap(find.byKey(const Key('settings-simple-mode')));
    await tester.pumpAndSettle();
    expect((await store.load()).simpleMode, isFalse);

    await tester.tap(find.byKey(const Key('settings-large-text')));
    await tester.pumpAndSettle();
    expect((await store.load()).largeText, isTrue);

    await tester.tap(find.text('Help').first);
    await tester.pumpAndSettle();
    expect(find.text('What is Pocketdroid?'), findsOneWidget);
    expect(find.text('First setup'), findsOneWidget);
  });

  test('start and stop send desktop notifications', () async {
    final service = FakeService();
    service.instancesValue = [makeInstance()];
    final notifications = <String>[];
    final controller = AppController(
      service: service,
      prefsStore: tempStore(),
      onNotify: (title, body) => notifications.add('$title|$body'),
    );
    addTearDown(controller.dispose);

    await controller.start('Work');
    await controller.stop('Work');

    expect(notifications, [
      'Android started|Work is running.',
      'Android stopped|Work stopped.',
    ]);
  });
}
