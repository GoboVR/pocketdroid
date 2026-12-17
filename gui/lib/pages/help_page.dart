// SPDX-License-Identifier: GPL-3.0-or-later
//! Help page with short, plain-language notes.

import 'package:material_ui/material_ui.dart';

import '../widgets/common.dart';

class HelpPage extends StatelessWidget {
  const HelpPage({super.key});

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 860),
          child: const Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageHeader(
                title: 'Help',
                subtitle: 'Short answers to common questions.',
              ),
              SizedBox(height: 20),
              _HelpCard(
                icon: Icons.phone_android,
                title: 'What is Pocketdroid?',
                body:
                    'Pocketdroid runs LineageOS (Android) in a virtual machine on your PC. Each Android is separate and has its own apps and data. It is free, has no ads and sends no information anywhere.',
              ),
              _HelpCard(
                icon: Icons.auto_fix_high,
                title: 'First setup',
                body:
                    'When you create an Android, Pocketdroid downloads LineageOS once and finishes the Android welcome screen for you. It turns on USB debugging, allows this PC, and applies your language, look and time zone. This takes a few minutes. You do not need to touch Android.',
              ),
              _HelpCard(
                icon: Icons.usb,
                title: 'If automatic setup did not finish',
                body:
                    'Start the Android in a window. Finish the welcome screen by hand (you can skip Google and Wi-Fi). Then open Settings > About phone and tap Build number 7 times. Open Settings > System > Developer options and turn on USB debugging. When Android asks "Allow USB debugging?", tick "Always allow from this computer" and tap Allow. You can then press Finish setup on the Android card to try the automatic steps again.',
              ),
              _HelpCard(
                icon: Icons.desktop_windows_outlined,
                title: 'Window and background',
                body:
                    'Start opens the Android in its own window. Start in background runs Android without a window so it keeps running behind other apps. Pause freezes Android for now; Resume continues it. Stop turns Android off safely.',
              ),
              _HelpCard(
                icon: Icons.speed,
                title: 'Speed and graphics',
                body:
                    'Pocketdroid uses hardware acceleration on this PC when it is available. If Check PC shows a warning about speed, open Check PC for the exact steps. Hardware graphics is experimental and can crash some Windows graphics drivers, so keep Automatic unless you want to try it.',
              ),
              _HelpCard(
                icon: Icons.lock_outline,
                title: 'Privacy and safety',
                body:
                    'Pocketdroid does not use an account, telemetry or ads. Android only sees a local network connection from this PC. Never run apps you do not trust: an Android virtual machine can be as risky as a real phone.',
              ),
              _HelpCard(
                icon: Icons.info_outline,
                title: 'About',
                body:
                    'Pocketdroid is free software under the GPL-3.0-or-later license. It uses QEMU and LineageOS. This app is AI-assisted and lightly reviewed by a human; read the license and test it in a sandbox first if you need strong safety.',
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _HelpCard extends StatelessWidget {
  const _HelpCard({
    required this.icon,
    required this.title,
    required this.body,
  });

  final IconData icon;
  final String title;
  final String body;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Card(
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(icon, color: scheme.primary),
              const SizedBox(width: 14),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      title,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 6),
                    Text(body),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
