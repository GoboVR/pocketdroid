// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration test against the real `pocketdroid` CLI binary.
//!
//! Runs only when `POCKETDROID_TEST_CLI` points to the CLI executable:
//!   POCKETDROID_TEST_CLI=/path/to/pocketdroid flutter test test/real_cli_test.dart

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/models.dart';
import 'package:pocketdroid_gui/pocketdroid_cli.dart';

void main() {
  final cliPath = Platform.environment['POCKETDROID_TEST_CLI'];
  final skipReason = cliPath == null || cliPath.isEmpty
      ? 'Set POCKETDROID_TEST_CLI to the pocketdroid CLI path.'
      : null;

  group('real pocketdroid CLI', () {
    late Directory home;

    setUp(() {
      home = Directory.systemTemp.createTempSync('pd_gui_cli_');
    });

    tearDown(() {
      if (home.existsSync()) home.deleteSync(recursive: true);
    });

    PocketdroidCli cli() {
      return PocketdroidCli(
        executable: cliPath!,
        runner: (exe, args) => Process.run(
          exe,
          args,
          runInShell: false,
          environment: {
            ...Platform.environment,
            'POCKETDROID_HOME': home.path,
          },
        ),
      );
    }

    test('reads info, versions, doctor and instances', () async {
      final c = cli();
      final info = await c.info();
      expect(info.version, isNotEmpty);
      expect(info.dataDir.toLowerCase(), contains('pd_gui_cli_'));

      final versions = await c.versions();
      expect(versions, isNotEmpty);
      expect(versions.any((v) => v.id == 'lineage-24.0'), isTrue);
      expect(versions.any((v) => v.recommended), isTrue);

      final report = await c.doctor();
      expect(report.checks, isNotEmpty);
      expect(report.checks.any((h) => h.id == 'qemu'), isTrue);

      final list = await c.listInstances();
      expect(list, isEmpty);
    });

    test('maps a real CLI error to a plain message', () async {
      expect(
        () => cli().status('NoSuchAndroid'),
        throwsA(
          isA<PocketdroidException>().having(
            (e) => e.message,
            'message',
            isNotEmpty,
          ),
        ),
      );
    });
  }, skip: skipReason);
}
