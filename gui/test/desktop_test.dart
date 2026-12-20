// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the tray, hide-to-tray and notification integration.

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/desktop.dart';

class FakeDesktopBackend implements DesktopBackend {
  bool trayAvailable = true;
  bool notificationsInitialized = false;
  final List<String> notifications = [];
  String? iconAsset;
  VoidCallback? onShow;
  VoidCallback? onQuit;
  VoidCallback? onClose;
  bool trayCreated = false;
  bool shown = false;
  bool disposed = false;

  @override
  Future<void> initNotifications() async {
    notificationsInitialized = true;
  }

  @override
  Future<void> showNotification(String title, String body) async {
    notifications.add('$title|$body');
  }

  @override
  Future<bool> createTray({
    required String iconAsset,
    required VoidCallback onShow,
    required VoidCallback onQuit,
  }) async {
    if (!trayAvailable) return false;
    trayCreated = true;
    this.iconAsset = iconAsset;
    this.onShow = onShow;
    this.onQuit = onQuit;
    return true;
  }

  @override
  void listenForClose(VoidCallback onClose) {
    this.onClose = onClose;
  }

  @override
  void showWindow() {
    shown = true;
  }

  @override
  Future<void> dispose() async {
    disposed = true;
    onShow = null;
    onQuit = null;
    onClose = null;
  }
}

void main() {
  test('starts notifications and tray, and shows the window from the tray', () async {
    final backend = FakeDesktopBackend();
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    await integration.start();

    expect(backend.notificationsInitialized, isTrue);
    expect(backend.trayCreated, isTrue);
    expect(backend.iconAsset, 'assets/tray_icon.png');
    expect(backend.onShow, isNotNull);
    expect(backend.onQuit, isNotNull);
    expect(backend.onClose, isNotNull);

    backend.onShow!();
    expect(backend.shown, isTrue);
  });

  test('works without a tray and leaves normal close behavior', () async {
    final backend = FakeDesktopBackend()..trayAvailable = false;
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    await integration.start();

    expect(backend.notificationsInitialized, isTrue);
    expect(backend.trayCreated, isFalse);
    expect(backend.onShow, isNull);
    expect(backend.onQuit, isNull);
    expect(backend.onClose, isNull);
    expect(backend.disposed, isFalse);
  });

  test('hiding the window shows the tray notice only once', () async {
    final backend = FakeDesktopBackend();
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    await integration.start();

    backend.onClose!();
    backend.onClose!();
    await pumpEventQueue();

    expect(backend.notifications, [
      'Pocketdroid is still running|Choose Show Pocketdroid in the tray menu to open the window, or Quit Pocketdroid to exit.',
    ]);
  });

  test('tray quit menu disposes the tray and exits', () async {
    final backend = FakeDesktopBackend();
    var exited = false;
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {
        exited = true;
      },
    );
    await integration.start();
    backend.onQuit!();
    await pumpEventQueue();

    expect(backend.disposed, isTrue);
    expect(exited, isTrue);
  });

  test('dispose removes the close handler', () async {
    final backend = FakeDesktopBackend();
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    await integration.start();
    expect(backend.onClose, isNotNull);

    await integration.dispose();

    expect(backend.disposed, isTrue);
    expect(backend.onClose, isNull);
  });

  test('dispose during start prevents tray setup', () async {
    final backend = FakeDesktopBackend();
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    final starting = integration.start();
    await integration.dispose();
    await starting;

    expect(backend.trayCreated, isFalse);
    expect(backend.onClose, isNull);
  });

  test('notify forwards to the backend', () async {
    final backend = FakeDesktopBackend();
    final integration = DesktopIntegration(
      backend: backend,
      exitApp: () async {},
    );
    await integration.notify('Android started', 'Work is running.');

    expect(backend.notifications, ['Android started|Work is running.']);
  });
}
