// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the CLI JSON adapter and preference storage.

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/models.dart';
import 'package:pocketdroid_gui/pocketdroid_cli.dart';
import 'package:pocketdroid_gui/prefs.dart';

ProcessResult result(String stdout, [int exitCode = 0, String stderr = '']) {
  return ProcessResult(0, exitCode, stdout, stderr);
}

void main() {
  group('PocketdroidCli', () {
    test('lists instances from JSON', () async {
      late List<String> command;
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          command = [exe, ...args];
          return result(
            jsonEncode({
              'ok': true,
              'instances': [
                {
                  'id': 'id1',
                  'name': 'Work',
                  'version': 'lineage-24.0',
                  'arch': 'x86_64',
                  'cpus': 2,
                  'ram_mb': 3072,
                  'storage_gb': 16,
                  'gpu_mode': 'auto',
                  'language': 'de-DE',
                  'theme': 'light',
                  'timezone': 'Europe/Berlin',
                  'pre_setup_done': true,
                  'running': true,
                  'paused': false,
                  'adb_port': 5555,
                  'headless': true,
                  'accel': 'whpx',
                },
              ],
            }),
          );
        },
      );
      final list = await cli.listInstances();
      expect(command, ['pd', 'list', '--json']);
      expect(list, hasLength(1));
      expect(list.first.name, 'Work');
      expect(list.first.isRunning, isTrue);
      expect(list.first.adbPort, 5555);
      expect(list.first.accel, 'whpx');
    });

    test('apps, launch, uninstall and install call the right commands', () async {
      final commands = <List<String>>[];
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          commands.add([exe, ...args]);
          if (args.first == 'apps') {
            return result(
              jsonEncode({
                'ok': true,
                'apps': [
                  {'package': 'org.fdroid.fdroid'},
                ],
              }),
            );
          }
          return result(jsonEncode({'ok': true}));
        },
      );
      final apps = await cli.apps('Work');
      await cli.launchApp('Work', 'org.fdroid.fdroid');
      await cli.uninstallApp('Work', 'org.fdroid.fdroid');
      await cli.installApk('Work', '/home/me/app.apk');
      expect(apps.single.package, 'org.fdroid.fdroid');
      expect(commands, [
        ['pd', 'apps', 'Work', '--json'],
        ['pd', 'launch', 'Work', 'org.fdroid.fdroid', '--json'],
        ['pd', 'uninstall', 'Work', 'org.fdroid.fdroid', '--yes', '--json'],
        ['pd', 'install', 'Work', '/home/me/app.apk', '--json'],
      ]);
    });

    test('addons lists add-on state and steps', () async {
      late List<String> command;
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          command = [exe, ...args];
          return result(
            jsonEncode({
              'ok': true,
              'addons': [
                {
                  'id': 'gapps',
                  'name': 'GApps (OpenGApps)',
                  'summary': 'Google Play services and the Play Store.',
                  'warning': 'Community package.',
                  'installed': false,
                  'state': 'not_installed',
                  'detail': 'No Google apps were found on this Android.',
                  'creation_only': true,
                  'supported': true,
                  'support_note': '',
                  'install_steps': ['Choose Google apps when you create an Android.'],
                  'remove_steps': ['Delete the Android.'],
                },
                {
                  'id': 'supersu',
                  'name': 'SuperSU',
                  'summary': 'Root access with SuperSU.',
                  'warning': 'Old root option.',
                  'installed': false,
                  'state': 'not_installed',
                  'detail': 'SuperSU is not installed on this Android.',
                  'creation_only': false,
                  'supported': false,
                  'support_note': 'SuperSU v2.82 supports Android 2.3 to 7.1.',
                  'install_steps': ['Sideload SuperSU in recovery.'],
                  'remove_steps': ['Use Full unroot.'],
                },
              ],
            }),
          );
        },
      );
      final list = await cli.addons('Work');
      expect(command, ['pd', 'addons', 'Work', '--json']);
      expect(list, hasLength(2));
      expect(list.first.id, 'gapps');
      expect(list.first.name, 'GApps (OpenGApps)');
      expect(list.first.installed, isFalse);
      expect(list.first.creationOnly, isTrue);
      expect(list.first.supported, isTrue);
      expect(list.first.supportNote, isEmpty);
      expect(list.first.installSteps, ['Choose Google apps when you create an Android.']);
      expect(list.first.removeSteps, ['Delete the Android.']);
      expect(list.last.id, 'supersu');
      expect(list.last.supported, isFalse);
      expect(list.last.supportNote, 'SuperSU v2.82 supports Android 2.3 to 7.1.');
    });

    test('create passes all options and skip flag', () async {
      late List<String> command;
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          command = [exe, ...args];
          return result(
            jsonEncode({
              'ok': true,
              'instance': {
                'id': 'id1',
                'name': 'Test',
                'version': 'lineage-24.0',
                'arch': 'x86_64',
                'pre_setup_done': false,
              },
              'setup': null,
            }),
          );
        },
      );
      final created = await cli.create(
        const CreateOptions(
          name: 'Test',
          versionId: 'lineage-24.0',
          language: 'de-DE',
          theme: 'light',
          timezone: 'Europe/Berlin',
          arch: 'x86_64',
          cpus: 4,
          ramMb: 4096,
          storageGb: 32,
          gpuMode: 'software',
          noSetup: true,
        ),
      );
      expect(command, [
        'pd',
        'create',
        'Test',
        '--version',
        'lineage-24.0',
        '--language',
        'de-DE',
        '--theme',
        'light',
        '--timezone',
        'Europe/Berlin',
        '--arch',
        'x86_64',
        '--cpus',
        '4',
        '--ram',
        '4096',
        '--storage',
        '32',
        '--gpu',
        'software',
        '--display',
        'desktop',
        '--no-setup',
        '--json',
      ]);
      expect(created.setup, isNull);
      expect(created.instance.preSetupDone, isFalse);
    });

    test('create parses setup result', () async {
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async => result(
          jsonEncode({
            'ok': true,
            'instance': {'id': 'id1', 'name': 'Test', 'pre_setup_done': true},
            'setup': {
              'done': true,
              'message': 'Test is ready. USB debugging is on and this PC is allowed.',
            },
          }),
        ),
      );
      final created = await cli.create(
        const CreateOptions(
          name: 'Test',
          versionId: 'lineage-24.0',
          language: 'en-US',
          theme: 'dark',
          timezone: 'UTC',
        ),
      );
      expect(created.setup?.done, isTrue);
      expect(created.setup?.message, contains('USB debugging is on'));
    });

    test('maps CLI error JSON to PocketdroidException', () async {
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async => result(
          jsonEncode({
            'ok': false,
            'error': {
              'code': 'already_exists',
              'message': 'An Android named "Work" already exists.',
              'fix': 'Choose another name.',
            },
          }),
          1,
        ),
      );
      expect(
        () => cli.create(
          const CreateOptions(
            name: 'Work',
            versionId: 'lineage-24.0',
            language: 'en-US',
            theme: 'dark',
            timezone: 'UTC',
          ),
        ),
        throwsA(
          isA<PocketdroidException>()
              .having((e) => e.message, 'message', contains('already exists'))
              .having((e) => e.fix, 'fix', 'Choose another name.'),
        ),
      );
    });

    test('doctor accepts ok:false with checks and non-zero exit', () async {
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async => result(
          jsonEncode({
            'ok': false,
            'ready': false,
            'checks': [
              {
                'id': 'qemu',
                'title': 'Virtual machine engine (QEMU)',
                'ok': false,
                'detail': 'QEMU is not installed.',
                'fix': 'Install QEMU.',
                'fatal': true,
              },
            ],
          }),
          1,
        ),
      );
      final report = await cli.doctor();
      expect(report.ready, isFalse);
      expect(report.checks.single.title, contains('QEMU'));
      expect(report.checks.single.fix, 'Install QEMU.');
    });

    test('delete always uses --force', () async {
      late List<String> command;
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          command = [exe, ...args];
          return result(jsonEncode({'ok': true, 'deleted': 'Work'}));
        },
      );
      await cli.delete('Work');
      expect(command, ['pd', 'delete', 'Work', '--force', '--json']);
    });

    test('start headless adds --headless', () async {
      late List<String> command;
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async {
          command = [exe, ...args];
          return result(
            jsonEncode({
              'ok': true,
              'instance': {'id': 'id1', 'name': 'Work', 'running': true},
            }),
          );
        },
      );
      final started = await cli.start('Work', headless: true);
      expect(command, ['pd', 'start', 'Work', '--headless', '--json']);
      expect(started.isRunning, isTrue);
    });

    test('unreadable output gives a plain error', () async {
      final cli = PocketdroidCli(
        executable: 'pd',
        runner: (exe, args) async => result('not json', 0),
      );
      expect(
        cli.listInstances,
        throwsA(isA<PocketdroidException>()),
      );
    });

    test('missing program gives a plain error', () async {
      final cli = PocketdroidCli(
        executable: 'missing-pocketdroid',
        runner: (exe, args) async {
          throw ProcessException(exe, args, 'not found', 2);
        },
      );
      expect(
        cli.info,
        throwsA(
          isA<PocketdroidException>()
              .having((e) => e.message, 'message', contains('could not start'))
              .having((e) => e.fix, 'fix', contains('POCKETDROID_CLI')),
        ),
      );
    });
  });

  group('AppPrefsStore', () {
    test('saves and loads preferences', () async {
      final dir = await Directory.systemTemp.createTemp('pd_prefs_');
      addTearDown(() => dir.delete(recursive: true));
      final store = AppPrefsStore(File('${dir.path}/gui_prefs.json'));
      expect((await store.load()).simpleMode, isTrue);
      await store.save(
        const AppPrefs(
          theme: AppThemeChoice.dark,
          simpleMode: false,
          largeText: true,
        ),
      );
      final loaded = await store.load();
      expect(loaded.theme, AppThemeChoice.dark);
      expect(loaded.simpleMode, isFalse);
      expect(loaded.largeText, isTrue);
    });

    test('broken file falls back to defaults', () async {
      final dir = await Directory.systemTemp.createTemp('pd_prefs_');
      addTearDown(() => dir.delete(recursive: true));
      final file = File('${dir.path}/gui_prefs.json');
      await file.writeAsString('{broken');
      final loaded = await AppPrefsStore(file).load();
      expect(loaded.theme, AppThemeChoice.system);
      expect(loaded.simpleMode, isTrue);
    });
  });
}
