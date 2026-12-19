// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiny VNC (RFB 3.8) client for the local QEMU screen stream.
//!
//! It supports only what the device frame needs: no password (localhost only), Raw pixel
//! updates, pointer and key events. It is small enough to keep inside the app.

import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

class VncException implements Exception {
  VncException(this.message);

  final String message;

  @override
  String toString() => message;
}

typedef VncFrameCallback = void Function(Uint8List rgba, int width, int height);

class VncClient {
  VncClient({this.connectTimeout = const Duration(seconds: 6)});

  final Duration connectTimeout;

  Socket? _socket;
  StreamSubscription<Uint8List>? _subscription;
  _ByteQueue? _queue;
  bool _closed = false;
  bool _connected = false;

  int width = 0;
  int height = 0;
  Uint8List _frame = Uint8List(0);

  bool get isConnected => _connected && !_closed;

  /// Connect and finish the RFB handshake. Updates then arrive through [onFrame].
  /// [onClosed] is called once if the stream stops (reason is plain English).
  Future<void> connect(
    String host,
    int port, {
    required VncFrameCallback onFrame,
    void Function(String reason)? onClosed,
  }) async {
    if (_closed) throw VncException('The screen connection is closed.');
    final Socket socket;
    try {
      socket = await Socket.connect(host, port, timeout: connectTimeout);
    } on SocketException {
      throw VncException('The Android screen is not ready yet.');
    } on TimeoutException {
      throw VncException('The Android screen is not ready yet.');
    }
    _socket = socket;
    try {
      socket.setOption(SocketOption.tcpNoDelay, true);
    } catch (_) {}
    final queue = _ByteQueue();
    _queue = queue;
    _subscription = socket.listen(
      queue.add,
      onError: (Object e) {
        queue.fail(VncException('The screen connection stopped.'));
        if (!_closed) {
          _failConnection(onClosed, 'The screen connection stopped.');
        }
      },
      onDone: () {
        queue.end();
        if (!_closed) {
          _failConnection(
            onClosed,
            'Android stopped or restarted. Start it again to see the screen.',
          );
        }
      },
      cancelOnError: true,
    );
    try {
      await _handshake(socket, queue);
    } catch (e) {
      _closeSocket();
      rethrow;
    }
    _connected = true;
    unawaited(_readLoop(queue, onFrame, onClosed));
  }

  void _failConnection(void Function(String reason)? onClosed, String reason) {
    if (_closed) return;
    final wasConnected = _connected;
    _connected = false;
    _closed = true;
    _closeSocket();
    if (wasConnected || onClosed != null) onClosed?.call(reason);
  }

  Future<void> _handshake(Socket socket, _ByteQueue q) async {
    final bannerBytes = await q.read(12, timeout: connectTimeout);
    final banner = latin1.decode(bannerBytes);
    if (!banner.startsWith('RFB 003.')) {
      throw VncException('The Android screen sent an unknown stream.');
    }
    socket.add(ascii.encode('RFB 003.008\n'));

    final countBytes = await q.read(1, timeout: connectTimeout);
    final count = countBytes[0];
    if (count == 0) {
      final len = _be32(await q.read(4, timeout: connectTimeout));
      final reason = await q.read(len, timeout: connectTimeout);
      throw VncException(
        'The Android screen refused the connection: ${latin1.decode(reason)}',
      );
    }
    final types = await q.read(count, timeout: connectTimeout);
    if (!types.contains(1)) {
      throw VncException('The Android screen needs a password.');
    }
    socket.add([1]); // security type None
    final result = await q.read(4, timeout: connectTimeout);
    if (_be32(result) != 0) {
      throw VncException('The Android screen refused the connection.');
    }

    socket.add([1]); // ClientInit, shared desktop
    final init = await q.read(4, timeout: connectTimeout);
    width = _be16(init, 0);
    height = _be16(init, 2);
    if (width <= 0 || height <= 0 || width > 4096 || height > 4096) {
      throw VncException('The Android screen has an odd size.');
    }
    await q.read(16, timeout: connectTimeout); // server pixel format
    final nameLen = _be32(await q.read(4, timeout: connectTimeout));
    if (nameLen > 0 && nameLen < 4096) {
      await q.read(nameLen, timeout: connectTimeout);
    } else if (nameLen > 0) {
      throw VncException('The Android screen sent a bad answer.');
    }
    _frame = Uint8List(width * height * 4);

    // Ask for 32-bit R G B in memory order (little endian: red at bit 0).
    socket.add(const [
      0, 0, 0, 0, // SetPixelFormat
      32, 24, 0, 1, // 32 bpp, depth 24, little endian, true colour
      0, 255, 0, 255, 0, 255, // max red, green, blue
      0, 8, 16, // red, green, blue shift
      0, 0, 0, // padding
    ]);
    // Raw (0) and DesktopSize (-223): QEMU changes the screen mode while Android boots.
    socket.add(const [
      2, 0, 0, 2,
      0, 0, 0, 0,
      0xff, 0xff, 0xff, 0x21,
    ]);
    _requestUpdate(false);
  }

  Future<void> _readLoop(
    _ByteQueue q,
    VncFrameCallback onFrame,
    void Function(String reason)? onClosed,
  ) async {
    try {
      while (!_closed) {
        final header = await q.read(1);
        final type = header[0];
        if (type == 0) {
          // FramebufferUpdate
          await q.read(1);
          final nrects = _be16(await q.read(2), 0);
          var changed = false;
          var full = false;
          for (var i = 0; i < nrects; i++) {
            final hdr = await q.read(12);
            final x = _be16(hdr, 0);
            final y = _be16(hdr, 2);
            final w = _be16(hdr, 4);
            final h = _be16(hdr, 6);
            final encoding = _be32(hdr, 8);
            if (encoding == -223) {
              // DesktopSize: QEMU puts the new size in the rectangle width and height.
              if (w > 0 && h > 0 && w <= 4096 && h <= 4096) {
                width = w;
                height = h;
                _frame = Uint8List(width * height * 4);
                full = true;
              }
              continue;
            }
            if (encoding != 0) {
              throw VncException('Unsupported screen update ($encoding).');
            }
            final rowBytes = w * 4;
            if (x + w > width || y + h > height) {
              throw VncException('The Android screen sent a bad screen area.');
            }
            for (var row = 0; row < h; row++) {
              final pixels = await q.read(rowBytes);
              final start = ((y + row) * width + x) * 4;
              _frame.setRange(start, start + rowBytes, pixels);
              for (var px = start + 3; px < start + rowBytes; px += 4) {
                _frame[px] = 255;
              }
            }
            changed = true;
          }
          if (_closed) break;
          if (changed) {
            onFrame(Uint8List.fromList(_frame), width, height);
          }
          _requestUpdate(!full);
        } else if (type == 1) {
          // SetColourMapEntries (not used in true colour mode)
          await q.read(3);
          final n = _be16(await q.read(2), 0);
          await q.read(n * 6);
        } else if (type == 2) {
          // Bell: ignore
        } else if (type == 3) {
          // ServerCutText: ignore text
          await q.read(3);
          final len = _be32(await q.read(4));
          await q.read(len);
        } else {
          throw VncException('Unexpected screen message ($type).');
        }
      }
    } catch (e) {
      if (_closed) return;
      final reason = e is VncException
          ? e.message
          : 'The screen connection stopped. Start Android again to see the screen.';
      _failConnection(onClosed, reason);
    }
  }

  void _requestUpdate(bool incremental) {
    final s = _socket;
    if (s == null || _closed) return;
    s.add([
      3,
      incremental ? 1 : 0,
      ..._u16(0),
      ..._u16(0),
      ..._u16(width),
      ..._u16(height),
    ]);
  }

  void _send(List<int> bytes) {
    final s = _socket;
    if (s == null || _closed) return;
    s.add(bytes);
  }

  /// Send a pointer position. [mask]: 1 = left button, 8 = wheel up, 16 = wheel down.
  void sendPointer(int mask, int x, int y) {
    if (width <= 0 || height <= 0) return;
    final cx = x.clamp(0, width - 1);
    final cy = y.clamp(0, height - 1);
    _send([5, mask & 0xff, ..._u16(cx), ..._u16(cy)]);
  }

  /// Send a key press or release. [keysym] is an X11 keysym (ASCII for letters/digits).
  void sendKey(bool down, int keysym) {
    _send([4, down ? 1 : 0, 0, 0, ..._u32(keysym)]);
  }

  void close() {
    if (_closed) return;
    _closed = true;
    _connected = false;
    _closeSocket();
  }

  void _closeSocket() {
    _queue?.fail(VncException('closed'));
    final sub = _subscription;
    _subscription = null;
    sub?.cancel();
    _socket?.destroy();
    _socket = null;
  }

  static int _be16(Uint8List b, int off) => (b[off] << 8) | b[off + 1];

  static int _be32(Uint8List b, [int off = 0]) {
    final v =
        (b[off] << 24) | (b[off + 1] << 16) | (b[off + 2] << 8) | b[off + 3];
    return v >= 0x80000000 ? v - 0x100000000 : v;
  }

  static List<int> _u16(int v) => [(v >> 8) & 0xff, v & 0xff];

  static List<int> _u32(int v) => [
    (v >> 24) & 0xff,
    (v >> 16) & 0xff,
    (v >> 8) & 0xff,
    v & 0xff,
  ];
}

class _ByteQueue {
  final List<int> _data = <int>[];
  int _pos = 0;
  Completer<void>? _waiter;
  Object? _error;
  bool _ended = false;

  void add(Uint8List chunk) {
    _data.addAll(chunk);
    _wake();
  }

  void fail(Object error) {
    _error ??= error;
    _ended = true;
    _wake();
  }

  void end() {
    _ended = true;
    _wake();
  }

  void _wake() {
    final w = _waiter;
    _waiter = null;
    if (w != null && !w.isCompleted) w.complete();
  }

  int get _available => _data.length - _pos;

  Future<Uint8List> read(int n, {Duration? timeout}) async {
    if (n <= 0) return Uint8List(0);
    while (_available < n) {
      if (_error != null) {
        throw _error!;
      }
      if (_ended) {
        throw VncException('The Android screen closed the connection.');
      }
      final c = Completer<void>();
      _waiter = c;
      if (timeout != null) {
        try {
          await c.future.timeout(timeout);
        } on TimeoutException {
          if (identical(_waiter, c)) _waiter = null;
          throw VncException('The Android screen did not answer in time.');
        }
      } else {
        await c.future;
      }
    }
    final out = Uint8List.fromList(_data.sublist(_pos, _pos + n));
    _pos += n;
    if (_pos > 65536 && _pos == _data.length) {
      _data.clear();
      _pos = 0;
    } else if (_pos > 1048576) {
      _data.removeRange(0, _pos);
      _pos = 0;
    }
    return out;
  }
}
