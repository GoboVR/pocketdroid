// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit test for the small VNC client against a fake RFB 3.8 server.

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:pocketdroid_gui/vnc.dart';

class _Reader {
  _Reader(Stream<List<int>> stream) {
    _sub = stream.listen((chunk) {
      _data.addAll(chunk);
      _wake();
    });
  }

  late final StreamSubscription<List<int>> _sub;
  final List<int> _data = <int>[];
  int _pos = 0;
  Completer<void>? _waiter;
  bool _done = false;

  void _wake() {
    final w = _waiter;
    _waiter = null;
    if (w != null && !w.isCompleted) w.complete();
  }

  Future<Uint8List> read(int n) async {
    while (_data.length - _pos < n) {
      if (_done) throw StateError('closed');
      final c = Completer<void>();
      _waiter = c;
      await c.future.timeout(const Duration(seconds: 5));
    }
    final out = Uint8List.fromList(_data.sublist(_pos, _pos + n));
    _pos += n;
    return out;
  }

  void close() {
    _done = true;
    _wake();
    _sub.cancel();
  }
}

void main() {
  test('VNC client handshake, frame, pointer and key', () async {
    final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(server.close);
    final gotPointer = Completer<List<int>>();
    final gotKeyDown = Completer<List<int>>();
    final gotKeyUp = Completer<List<int>>();

    server.listen((socket) async {
      final reader = _Reader(socket);
      try {
        socket.add(utf8.encode('RFB 003.008\n'));
        final version = await reader.read(12);
        expect(utf8.decode(version), 'RFB 003.008\n');
        socket.add([1, 1]); // one security type: None
        expect((await reader.read(1))[0], 1);
        socket.add([0, 0, 0, 0]); // SecurityResult OK
        expect((await reader.read(1))[0], 1); // ClientInit shared
        // ServerInit: 4x2 screen, 16-byte pixel format, name "test"
        socket.add([
          0, 4, 0, 2,
          ...List<int>.filled(16, 0),
          0, 0, 0, 4,
          ...utf8.encode('test'),
        ]);
        // Read client messages until the framebuffer request.
        var requested = false;
        while (!requested) {
          final type = (await reader.read(1))[0];
          if (type == 0) {
            await reader.read(19); // SetPixelFormat
          } else if (type == 2) {
            final count = await reader.read(3);
            final n = (count[1] << 8) | count[2];
            await reader.read(n * 4);
          } else if (type == 3) {
            final req = await reader.read(9);
            expect(req[0], 0); // first request is not incremental
            requested = true;
          } else if (type == 5) {
            final p = await reader.read(5);
            if (!gotPointer.isCompleted) {
              gotPointer.complete([type, ...p]);
            }
          } else if (type == 4) {
            final k = await reader.read(7);
            final msg = [type, ...k];
            if (k[0] == 1) {
              if (!gotKeyDown.isCompleted) gotKeyDown.complete(msg);
            } else {
              if (!gotKeyUp.isCompleted) gotKeyUp.complete(msg);
            }
          } else {
            fail('unexpected client message $type');
          }
        }
        // FramebufferUpdate: one Raw rect 4x2. Pixels are R,G,B,0 (little endian).
        final raw = <int>[];
        for (var i = 0; i < 8; i++) {
          raw.addAll([10 + i, 20 + i, 30 + i, 0]);
        }
        socket.add([
          0, 0, // FramebufferUpdate + pad
          0, 1, // one rect
          0, 0, 0, 0, 0, 4, 0, 2, // x, y, w, h
          0, 0, 0, 0, // Raw encoding
          ...raw,
        ]);
        // Keep reading pointer and key events until the client closes.
        var sentResize = false;
        while (true) {
          final type = (await reader.read(1))[0];
          if (type == 4) {
            final k = await reader.read(7);
            final msg = [type, ...k];
            if (k[0] == 1) {
              if (!gotKeyDown.isCompleted) gotKeyDown.complete(msg);
            } else {
              if (!gotKeyUp.isCompleted) gotKeyUp.complete(msg);
            }
          } else if (type == 5) {
            final p = await reader.read(5);
            if (!gotPointer.isCompleted) gotPointer.complete([type, ...p]);
          } else if (type == 3) {
            await reader.read(9);
            if (!sentResize) {
              sentResize = true;
              // DesktopSize rect (encoding -223) followed by a Raw 3x1 frame.
              socket.add([
                0, 0, 0, 2,
                0, 0, 0, 0, 0, 3, 0, 1,
                0xff, 0xff, 0xff, 0x21,
                0, 0, 0, 0, 0, 3, 0, 1, 0, 0, 0, 0,
                1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0,
              ]);
            }
          } else if (type == 0) {
            await reader.read(19);
          } else if (type == 2) {
            final count = await reader.read(3);
            final n = (count[1] << 8) | count[2];
            await reader.read(n * 4);
          }
        }
      } on StateError {
        reader.close();
      } catch (_) {
        reader.close();
      }
    });

    final frames = Completer<Uint8List>();
    final resized = Completer<Uint8List>();
    String? closedReason;
    final client = VncClient();
    await client.connect(
      '127.0.0.1',
      server.port,
      onFrame: (rgba, w, h) {
        if (w == 4 && h == 2) {
          if (!frames.isCompleted) frames.complete(rgba);
        } else {
          expect(w, 3);
          expect(h, 1);
          if (!resized.isCompleted) resized.complete(rgba);
        }
      },
      onClosed: (reason) => closedReason = reason,
    );
    expect(client.width, 4);
    expect(client.height, 2);
    final rgba = await frames.future.timeout(const Duration(seconds: 5));
    expect(rgba.length, 4 * 2 * 4);
    expect(rgba.sublist(0, 8), [10, 20, 30, 255, 11, 21, 31, 255]);
    expect(rgba.sublist(28, 32), [17, 27, 37, 255]);
    final resizedRgba = await resized.future.timeout(
      const Duration(seconds: 5),
    );
    expect(client.width, 3);
    expect(client.height, 1);
    expect(resizedRgba, [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255]);

    client.sendPointer(1, 2, 0);
    client.sendKey(true, 0x41);
    client.sendKey(false, 0x41);
    expect(await gotPointer.future.timeout(const Duration(seconds: 5)), [
      5,
      1,
      0,
      2,
      0,
      0,
    ]);
    expect(await gotKeyDown.future.timeout(const Duration(seconds: 5)), [
      4,
      1,
      0,
      0,
      0,
      0,
      0,
      0x41,
    ]);
    expect(await gotKeyUp.future.timeout(const Duration(seconds: 5)), [
      4,
      0,
      0,
      0,
      0,
      0,
      0,
      0x41,
    ]);
    client.close();
    expect(closedReason, isNull);
  });

  test('VNC client rejects a closed port with a plain message', () async {
    final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final port = server.port;
    await server.close();
    final client = VncClient();
    await expectLater(
      client.connect('127.0.0.1', port, onFrame: (_, _, _) {}),
      throwsA(isA<VncException>()),
    );
  });
}
