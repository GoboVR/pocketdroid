// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional live check against a running QEMU screen stream.
//! Set POCKETDROID_TEST_VNC_PORT (and POCKETDROID_TEST_VNC_WIDTH/HEIGHT) to run it.

import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/vnc.dart';

void main() {
  final portText = Platform.environment['POCKETDROID_TEST_VNC_PORT'];
  final wantW = int.tryParse(
    Platform.environment['POCKETDROID_TEST_VNC_WIDTH'] ?? '',
  );
  final wantH = int.tryParse(
    Platform.environment['POCKETDROID_TEST_VNC_HEIGHT'] ?? '',
  );
  test(
    'live QEMU screen stream sends a frame',
    () async {
      final port = int.parse(portText!);
      final frame = Completer<(int, int, Uint8List)>();
      final client = VncClient();
      await client.connect(
        '127.0.0.1',
        port,
        onFrame: (rgba, w, h) {
          if (frame.isCompleted) return;
          // QEMU starts at a small boot size and then changes to the Android screen shape.
          if (wantW != null && wantH != null && (w != wantW || h != wantH)) {
            return;
          }
          frame.complete((w, h, rgba));
        },
      );
      final (w, h, rgba) = await frame.future.timeout(
        const Duration(seconds: 45),
      );
      expect(w, wantW ?? w);
      expect(h, wantH ?? h);
      expect(rgba.length, w * h * 4);
      expect(client.width, w);
      expect(client.height, h);
      var nonBlack = 0;
      for (var i = 0; i < rgba.length; i += 4) {
        if (rgba[i] != 0 || rgba[i + 1] != 0 || rgba[i + 2] != 0) {
          nonBlack++;
        }
      }
      // A booted Android screen has many non-black pixels; a blank boot screen may not.
      // ignore: avoid_print
      print('VNC frame ${w}x$h, non-black pixels: $nonBlack');
      expect(rgba[3], 255);
      client.close();
    },
    timeout: const Timeout(Duration(seconds: 120)),
    skip: portText == null || portText.isEmpty
        ? 'POCKETDROID_TEST_VNC_PORT is not set'
        : false,
  );
}
