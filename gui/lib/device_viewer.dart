// SPDX-License-Identifier: GPL-3.0-or-later
//! Device frame window: shows the running Android screen inside a phone, tablet or
//! desktop border and sends taps, drags, scrolls and keys to the VM.

import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart' show PointerScrollEvent;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart' as services;

import 'widgets/common.dart';

import 'app_controller.dart';
import 'models.dart';
import 'vnc.dart';

class DeviceViewerPage extends StatefulWidget {
  const DeviceViewerPage({
    super.key,
    required this.controller,
    required this.instance,
    required this.vncPort,
  });

  final AppController controller;
  final InstanceInfo instance;
  final int vncPort;

  @override
  State<DeviceViewerPage> createState() => _DeviceViewerPageState();
}

class _DeviceViewerPageState extends State<DeviceViewerPage> {
  final FocusNode _focus = FocusNode(debugLabel: 'android-screen');
  final GlobalKey _screenKey = GlobalKey();
  VncClient? _vnc;
  ui.Image? _image;
  Uint8List? _pendingPixels;
  int _pendingWidth = 0;
  int _pendingHeight = 0;
  bool _decoding = false;
  bool _pressed = false;
  bool _connecting = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _connect();
  }

  @override
  void dispose() {
    _vnc?.close();
    _vnc = null;
    _image?.dispose();
    _focus.dispose();
    super.dispose();
  }

  Future<void> _connect() async {
    setState(() {
      _connecting = true;
      _error = null;
    });
    final client = VncClient();
    _vnc = client;
    try {
      await client.connect(
        '127.0.0.1',
        widget.vncPort,
        onFrame: _onFrame,
        onClosed: (reason) {
          if (!mounted) return;
          setState(() {
            _error = reason;
            _connecting = false;
          });
        },
      );
      if (!mounted) {
        client.close();
        return;
      }
      setState(() {
        _connecting = false;
      });
      _focus.requestFocus();
    } catch (e) {
      client.close();
      if (!mounted) return;
      setState(() {
        _connecting = false;
        _error = e is VncException
            ? e.message
            : 'Could not open the Android screen.';
      });
    }
  }

  void _onFrame(Uint8List rgba, int width, int height) {
    _pendingPixels = rgba;
    _pendingWidth = width;
    _pendingHeight = height;
    _decodeNext();
  }

  void _decodeNext() {
    if (_decoding) return;
    final pixels = _pendingPixels;
    final w = _pendingWidth;
    final h = _pendingHeight;
    if (pixels == null || w <= 0 || h <= 0) return;
    _pendingPixels = null;
    _decoding = true;
    ui.decodeImageFromPixels(pixels, w, h, ui.PixelFormat.rgba8888, (img) {
      _decoding = false;
      if (!mounted) {
        img.dispose();
        return;
      }
      final old = _image;
      setState(() {
        _image = img;
      });
      old?.dispose();
      _decodeNext();
    });
  }

  Offset? _screenPoint(Offset globalPosition) {
    final client = _vnc;
    final box = _screenKey.currentContext?.findRenderObject() as RenderBox?;
    if (client == null || box == null || !box.hasSize) return null;
    if (client.width <= 0 || client.height <= 0) return null;
    final local = box.globalToLocal(globalPosition);
    final x = (local.dx / box.size.width * client.width)
        .clamp(0, client.width - 1)
        .round();
    final y = (local.dy / box.size.height * client.height)
        .clamp(0, client.height - 1)
        .round();
    return Offset(x.toDouble(), y.toDouble());
  }

  void _pointer(Offset globalPosition, int mask) {
    final client = _vnc;
    final p = _screenPoint(globalPosition);
    if (client == null || p == null) return;
    client.sendPointer(mask, p.dx.round(), p.dy.round());
  }

  static final Map<services.LogicalKeyboardKey, int> _specialKeys = {
    services.LogicalKeyboardKey.enter: 0xff0d,
    services.LogicalKeyboardKey.numpadEnter: 0xff0d,
    services.LogicalKeyboardKey.backspace: 0xff08,
    services.LogicalKeyboardKey.tab: 0xff09,
    services.LogicalKeyboardKey.escape: 0xff1b,
    services.LogicalKeyboardKey.delete: 0xffff,
    services.LogicalKeyboardKey.insert: 0xff63,
    services.LogicalKeyboardKey.arrowUp: 0xff52,
    services.LogicalKeyboardKey.arrowDown: 0xff54,
    services.LogicalKeyboardKey.arrowLeft: 0xff51,
    services.LogicalKeyboardKey.arrowRight: 0xff53,
    services.LogicalKeyboardKey.home: 0xff50,
    services.LogicalKeyboardKey.end: 0xff57,
    services.LogicalKeyboardKey.pageUp: 0xff55,
    services.LogicalKeyboardKey.pageDown: 0xff56,
    services.LogicalKeyboardKey.space: 0x20,
    services.LogicalKeyboardKey.shiftLeft: 0xffe1,
    services.LogicalKeyboardKey.shiftRight: 0xffe1,
    services.LogicalKeyboardKey.controlLeft: 0xffe3,
    services.LogicalKeyboardKey.controlRight: 0xffe3,
    services.LogicalKeyboardKey.altLeft: 0xffe9,
    services.LogicalKeyboardKey.altRight: 0xffed,
    services.LogicalKeyboardKey.metaLeft: 0xffeb,
    services.LogicalKeyboardKey.metaRight: 0xffeb,
    services.LogicalKeyboardKey.f1: 0xffbe,
    services.LogicalKeyboardKey.f2: 0xffbf,
    services.LogicalKeyboardKey.f3: 0xffc0,
    services.LogicalKeyboardKey.f4: 0xffc1,
    services.LogicalKeyboardKey.f5: 0xffc2,
    services.LogicalKeyboardKey.f6: 0xffc3,
    services.LogicalKeyboardKey.f7: 0xffc4,
    services.LogicalKeyboardKey.f8: 0xffc5,
    services.LogicalKeyboardKey.f9: 0xffc6,
    services.LogicalKeyboardKey.f10: 0xffc7,
    services.LogicalKeyboardKey.f11: 0xffc8,
    services.LogicalKeyboardKey.f12: 0xffc9,
  };

  KeyEventResult _onKey(
    FocusNode node,
    services.KeyEvent event,
  ) {
    final client = _vnc;
    if (client == null) return KeyEventResult.ignored;
    if (event is! services.KeyDownEvent &&
        event is! services.KeyUpEvent) {
      return KeyEventResult.handled;
    }
    int? sym = _specialKeys[event.logicalKey];
    if (sym == null) {
      final ch = event.character;
      if (ch != null && ch.length == 1) {
        final code = ch.codeUnitAt(0);
        if (code >= 32 && code < 127) sym = code;
      }
    }
    if (sym == null && event is services.KeyDownEvent) {
      final label = event.logicalKey.keyLabel;
      if (label.length == 1) {
        final code = label.codeUnitAt(0);
        if (code >= 32 && code < 127) sym = code;
      }
    }
    if (sym == null) return KeyEventResult.ignored;
    client.sendKey(event is services.KeyDownEvent, sym);
    return KeyEventResult.handled;
  }

  Future<void> _stop() async {
    try {
      await widget.controller.stop(widget.instance.name);
    } catch (e) {
      if (!mounted) return;
      await showErrorDialog(context, e);
      return;
    }
    if (mounted) Navigator.of(context).pop();
  }

  String get _kind {
    final w = widget.instance.width;
    final h = widget.instance.height;
    if (h > w) return w <= 900 ? 'phone' : 'tablet';
    return 'desktop';
  }

  String get _shapeName {
    switch (_kind) {
      case 'phone':
        return 'Phone';
      case 'tablet':
        return 'Tablet';
      default:
        return 'Desktop';
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final w = widget.instance.width.toDouble();
    final h = widget.instance.height.toDouble();
    return Scaffold(
      appBar: AppBar(
        title: Text('${widget.instance.name} · $_shapeName ${w.round()}×${h.round()}'),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: OutlinedButton.icon(
              onPressed: _stop,
              icon: const Icon(Icons.stop),
              label: const Text('Stop Android'),
            ),
          ),
        ],
      ),
      body: Column(
        children: [
          if (_connecting)
            const LinearProgressIndicator(minHeight: 2)
          else
            const SizedBox(height: 2),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: LayoutBuilder(
                builder: (context, constraints) {
                  return Stack(
                    children: [
                      _buildFrame(
                        context,
                        w,
                        h,
                        constraints.biggest,
                      ),
                      if (_error != null)
                        Positioned(
                          left: 16,
                          right: 16,
                          bottom: 16,
                          child: _MessageBar(
                            message: _error!,
                            onRetry: _connect,
                          ),
                        ),
                    ],
                  );
                },
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: Text(
              'Click, drag and scroll on the screen to use Android. Type to send keys. '
              'Closing this view keeps Android running.',
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildFrame(
    BuildContext context,
    double screenW,
    double screenH,
    Size available,
  ) {
    final kind = _kind;
    final bezel = kind == 'phone' ? 16.0 : (kind == 'tablet' ? 26.0 : 8.0);
    final extraTop = kind == 'phone' ? 22.0 : (kind == 'tablet' ? 24.0 : 0.0);
    final extraBottom = kind == 'phone' ? 16.0 : (kind == 'tablet' ? 24.0 : 0.0);
    final side = kind == 'desktop' ? 0.0 : 6.0;
    final bodyRadius = kind == 'phone'
        ? 58.0
        : (kind == 'tablet' ? 38.0 : 12.0);
    final screenRadius = kind == 'phone'
        ? 38.0
        : (kind == 'tablet' ? 16.0 : 6.0);
    final left = bezel + side;
    final top = bezel + extraTop;
    final totalW = screenW + left * 2;
    final totalH = screenH + top + extraBottom + bezel;
    final body = Container(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(bodyRadius),
        border: Border.all(color: const Color(0xFF3B404B), width: 2),
        gradient: const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0xFF23262D), Color(0xFF0E1014)],
        ),
        boxShadow: const [
          BoxShadow(
            color: Color(0x66000000),
            blurRadius: 26,
            offset: Offset(0, 12),
          ),
        ],
      ),
    );

    final screenContent = _image == null
        ? ColoredBox(
            color: const Color(0xFF05070A),
            child: Center(
              child: _connecting
                  ? const CircularProgressIndicator()
                  : const Text(
                      'No screen yet',
                      style: TextStyle(color: Color(0xFF8A919E)),
                    ),
            ),
          )
        : RawImage(
            image: _image,
            width: screenW,
            height: screenH,
            fit: BoxFit.fill,
            filterQuality: FilterQuality.low,
          );

    return Focus(
      focusNode: _focus,
      autofocus: true,
      onKeyEvent: _onKey,
      child: FittedBox(
      fit: BoxFit.contain,
      child: SizedBox(
        width: totalW,
        height: totalH,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned(
              left: side,
              top: 0,
              width: totalW - side * 2,
              height: totalH,
              child: body,
            ),
            if (kind != 'desktop') ...[
              // Side buttons: volume on the left, power on the right.
              Positioned(
                left: 0,
                top: totalH * 0.18,
                child: _SideButton(height: kind == 'phone' ? 54 : 44),
              ),
              Positioned(
                left: 0,
                top: totalH * 0.27,
                child: _SideButton(height: kind == 'phone' ? 82 : 64),
              ),
              Positioned(
                right: 0,
                top: totalH * 0.23,
                child: _SideButton(height: kind == 'phone' ? 70 : 56),
              ),
              // Speaker slit in the top bezel.
              Positioned(
                left: totalW / 2 - (kind == 'phone' ? 28 : 36),
                top: bezel + (extraTop - 6) / 2,
                width: kind == 'phone' ? 56 : 72,
                height: 6,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: const Color(0xFF06070A),
                    borderRadius: BorderRadius.circular(3),
                  ),
                ),
              ),
            ],
            Positioned(
              left: left,
              top: top,
              width: screenW,
              height: screenH,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(screenRadius),
                child: ColoredBox(
                  color: const Color(0xFF000000),
                  child: Listener(
                    key: _screenKey,
                    behavior: HitTestBehavior.opaque,
                    onPointerDown: (e) {
                      _pressed = true;
                      _focus.requestFocus();
                      _pointer(e.position, 1);
                    },
                    onPointerMove: (e) {
                      _pointer(e.position, _pressed ? 1 : 0);
                    },
                    onPointerUp: (e) {
                      _pressed = false;
                      _pointer(e.position, 0);
                    },
                    onPointerCancel: (e) {
                      _pressed = false;
                      _pointer(e.position, 0);
                    },
                    onPointerSignal: (e) {
                      if (e is! PointerScrollEvent) return;
                      final mask = e.scrollDelta.dy > 0 ? 16 : 8;
                      _pointer(e.position, mask);
                      _pointer(e.position, 0);
                    },
                    child: screenContent,
                  ),
                ),
              ),
            ),
            if (kind == 'phone')
              Positioned(
                left: totalW / 2 - 5,
                top: top + 10,
                width: 10,
                height: 10,
                child: const DecoratedBox(
                  decoration: BoxDecoration(
                    color: Color(0xFF000000),
                    shape: BoxShape.circle,
                  ),
                ),
              ),
            if (kind == 'tablet')
              Positioned(
                left: totalW / 2 - 4,
                top: bezel + extraTop / 2 - 4,
                width: 8,
                height: 8,
                child: const DecoratedBox(
                  decoration: BoxDecoration(
                    color: Color(0xFF04060A),
                    shape: BoxShape.circle,
                  ),
                ),
              ),
          ],
        ),
      ),
      ),
    );
  }
}

class _SideButton extends StatelessWidget {
  const _SideButton({required this.height});

  final double height;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 4,
      height: height,
      decoration: BoxDecoration(
        color: const Color(0xFF2A2E36),
        borderRadius: BorderRadius.circular(2),
      ),
    );
  }
}

class _MessageBar extends StatelessWidget {
  const _MessageBar({required this.message, required this.onRetry});

  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Material(
      elevation: 2,
      borderRadius: BorderRadius.circular(12),
      color: scheme.surfaceContainerHighest,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Row(
          children: [
            Icon(Icons.info_outline, color: scheme.onSurfaceVariant),
            const SizedBox(width: 10),
            Expanded(child: Text(message)),
            const SizedBox(width: 8),
            TextButton(onPressed: onRetry, child: const Text('Try again')),
          ],
        ),
      ),
    );
  }
}
