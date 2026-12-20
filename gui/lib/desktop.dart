// SPDX-License-Identifier: GPL-3.0-or-later
//! Desktop tray icon, hide-to-tray window handling and desktop notifications.
//!
//! The platform plugins are behind a small backend so widget and unit tests
//! can use a fake without loading native plugins.

import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:tray_manager/tray_manager.dart';
import 'package:window_manager/window_manager.dart';

/// Platform calls used by [DesktopIntegration].
abstract class DesktopBackend {
  Future<void> initNotifications();
  Future<void> showNotification(String title, String body);

  /// Create the tray icon and its Show/Quit menu.
  ///
  /// Return true only when both the icon and the menu are ready. The
  /// integration enables hide-to-tray only after this succeeds.
  Future<bool> createTray({
    required String iconAsset,
    required VoidCallback onShow,
    required VoidCallback onQuit,
  });

  /// Register a close handler. Close requests are cancelled and the window is
  /// hidden before [onClose] is called. [dispose] removes the handler.
  void listenForClose(VoidCallback onClose);
  void showWindow();
  Future<void> dispose();
}

/// Real desktop backend using tray_manager, window_manager and
/// flutter_local_notifications.
class NativeDesktopBackend implements DesktopBackend {
  final FlutterLocalNotificationsPlugin _notifications =
      FlutterLocalNotificationsPlugin();
  bool _notificationsReady = false;
  int _nextNotificationId = 1;

  TrayIcon? _trayIcon;
  Menu? _menu;
  ListenerId? _trayListenerId;
  Window? _window;
  ListenerId? _windowListenerId;

  @override
  Future<void> initNotifications() async {
    if (!(Platform.isLinux || Platform.isWindows || Platform.isMacOS)) return;
    try {
      const settings = InitializationSettings(
        linux: LinuxInitializationSettings(
          defaultActionName: 'Open Pocketdroid',
        ),
        macOS: DarwinInitializationSettings(),
        windows: WindowsInitializationSettings(
          appName: 'Pocketdroid',
          appUserModelId: 'GoboVR.Pocketdroid',
          guid: '8f7d3a8e-2f7a-4d7b-a2d1-5c4f6b9e1a10',
        ),
      );
      await _notifications.initialize(settings: settings);
      _notificationsReady = true;
    } catch (error) {
      debugPrint('Desktop notifications are not available: $error');
    }
  }

  @override
  Future<void> showNotification(String title, String body) async {
    if (!_notificationsReady) return;
    try {
      await _notifications.show(
        id: _nextNotificationId++,
        title: title,
        body: body,
        notificationDetails: const NotificationDetails(
          linux: LinuxNotificationDetails(
            urgency: LinuxNotificationUrgency.normal,
          ),
          macOS: DarwinNotificationDetails(),
          windows: WindowsNotificationDetails(),
        ),
      );
    } catch (error) {
      debugPrint('Could not show a desktop notification: $error');
    }
  }

  @override
  Future<bool> createTray({
    required String iconAsset,
    required VoidCallback onShow,
    required VoidCallback onQuit,
  }) async {
    if (!(Platform.isLinux || Platform.isWindows || Platform.isMacOS)) {
      return false;
    }
    TrayIcon? tray;
    Menu? menu;
    ListenerId? trayListenerId;
    var ready = false;
    try {
      tray = TrayIcon.create();
      if (tray == null) return false;

      final icon = ImageAsset.fromAsset(iconAsset);
      if (icon != null) tray.icon = icon;
      tray.setTooltip('Pocketdroid');

      menu = Menu.create();
      if (menu == null) return false;

      final showItem = MenuItem.createWithLabelAndType(
        'Show Pocketdroid',
        MenuItemType.normal,
      );
      final quitItem = MenuItem.createWithLabelAndType(
        'Quit Pocketdroid',
        MenuItemType.normal,
      );
      if (showItem == null || quitItem == null) return false;
      showItem.addListener((event) {
        if (event is MenuItemClickedEvent) onShow();
      });
      quitItem.addListener((event) {
        if (event is MenuItemClickedEvent) onQuit();
      });
      menu.addItem(showItem);
      menu.addSeparator();
      menu.addItem(quitItem);
      tray.setContextMenu(menu);
      tray.setContextMenuTrigger(ContextMenuTrigger.rightClicked);

      // tray_manager does not emit click events on Linux. The menu works there.
      if (!Platform.isLinux) {
        trayListenerId = tray.addListener((event) {
          if (event is TrayIconClickedEvent ||
              event is TrayIconDoubleClickedEvent) {
            onShow();
          }
        });
      }
      ready = tray.setVisible(true);
    } catch (error) {
      debugPrint('Tray icon is not available: $error');
      ready = false;
    }
    if (!ready) {
      try {
        if (tray != null && trayListenerId != null) {
          tray.removeListener(trayListenerId);
        }
        tray?.setContextMenu(null);
        tray?.dispose();
        menu?.dispose();
      } catch (error) {
        debugPrint('Could not remove the unfinished tray icon: $error');
      }
      return false;
    }
    _trayIcon = tray;
    _menu = menu;
    _trayListenerId = trayListenerId;
    return true;
  }

  void _removeCloseListener() {
    final window = _window;
    final listenerId = _windowListenerId;
    if (window != null && listenerId != null) {
      window.removeListener(listenerId);
    }
    _windowListenerId = null;
  }

  @override
  void listenForClose(VoidCallback onClose) {
    final window = WindowManager.instance.getCurrent();
    if (window == null) return;
    _removeCloseListener();
    _window = window;
    _windowListenerId = window.addListener((event) {
      if (event is WindowCloseRequestedEvent) {
        event.request.cancel();
        window.hide();
        onClose();
      }
    });
  }

  @override
  void showWindow() {
    final window = WindowManager.instance.getCurrent() ?? _window;
    if (window == null) return;
    _window = window;
    window.show();
    window.restore();
    window.focus();
  }

  @override
  Future<void> dispose() async {
    _removeCloseListener();
    final tray = _trayIcon;
    final trayListenerId = _trayListenerId;
    final menu = _menu;
    _trayIcon = null;
    _trayListenerId = null;
    _menu = null;
    _window = null;
    try {
      if (tray != null && trayListenerId != null) {
        tray.removeListener(trayListenerId);
      }
      tray?.setContextMenu(null);
      tray?.dispose();
      menu?.dispose();
    } catch (error) {
      debugPrint('Could not remove the tray icon: $error');
    }
  }
}

/// Owns the desktop integration for the running app.
class DesktopIntegration {
  DesktopIntegration({
    DesktopBackend? backend,
    Future<void> Function()? exitApp,
  }) : _backend = backend ?? NativeDesktopBackend(),
       _exitApp = exitApp ?? _exitProcess;

  final DesktopBackend _backend;
  final Future<void> Function() _exitApp;

  bool _started = false;
  bool _disposed = false;
  bool _hiddenNoticeShown = false;

  Future<void> start() async {
    if (_started || _disposed) return;
    _started = true;
    await _backend.initNotifications();
    if (_disposed) return;
    final trayReady = await _backend.createTray(
      iconAsset: 'assets/tray_icon.png',
      onShow: show,
      onQuit: () => unawaited(quit()),
    );
    if (_disposed) {
      if (trayReady) await _backend.dispose();
      return;
    }
    if (!trayReady) {
      // Without a tray, keep the normal close behavior so the user can quit.
      debugPrint(
        'Tray icon is not available; closing the window will quit Pocketdroid.',
      );
      return;
    }
    _backend.listenForClose(_onHidden);
  }

  void _onHidden() {
    if (_hiddenNoticeShown || _disposed) return;
    _hiddenNoticeShown = true;
    unawaited(
      notify(
        'Pocketdroid is still running',
        'Choose Show Pocketdroid in the tray menu to open the window, or Quit Pocketdroid to exit.',
      ),
    );
  }

  Future<void> notify(String title, String body) {
    if (_disposed) return Future<void>.value();
    return _backend.showNotification(title, body);
  }

  void show() {
    if (_disposed) return;
    _backend.showWindow();
  }

  Future<void> quit() async {
    if (_disposed) return;
    _disposed = true;
    await _backend.dispose();
    await _exitApp();
  }

  Future<void> dispose() async {
    if (_disposed) return;
    _disposed = true;
    await _backend.dispose();
  }

  static Future<void> _exitProcess() async {
    exit(0);
  }
}
