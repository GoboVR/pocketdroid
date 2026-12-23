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
                    'Pocketdroid runs LineageOS, LineageOS TV, Bliss OS and old Android-x86/CM-x86 versions (Android) in a virtual machine on your PC. Each Android is separate and has its own apps and data. It is free, has no ads and sends no information anywhere.',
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
                icon: Icons.history,
                title: 'Old Android and TV images (Bliss OS 14-16, LineageOS TV, Android-x86 4.4-9.0, 1.6-4.3)',
                body:
                    'Old images use Bliss OS, LineageOS TV, Android-x86 or CM-x86 ISO files with legacy BIOS boot. Android-x86 and CM-x86 use 800x600 graphics; Bliss OS uses a virtio GPU at 1280x800. Create downloads the ISO once and installs Android to the virtual disk. If the automatic install does not finish, the card shows Not installed and an Install Android button; start the instance in a window and choose Installation in the BlissOS or Android-x86 boot menu. LineageOS TV 21.0 (Android 14) installs by hand: start it in a window, pick Install LineageOS 21.0, open Install BlissOS, choose GRUB and Erase disk, then Install and Finish. Old images have no automatic welcome screen setup: finish the first screens once in the window and turn on USB debugging by hand (Bliss OS 15 and 16 have adb ready after boot). Experimental builds may not boot.',
              ),
              _HelpCard(
                icon: Icons.apps,
                title: 'Apps inside Android',
                body:
                    'Open the Apps page to see the user apps in a running Android. You can open an app, install an .apk file from this PC (type its full path), or uninstall an app. Uninstalling removes the app and its data. A stopped Android shows no apps until you start it.',
              ),
              _HelpCard(
                icon: Icons.extension,
                title: 'Add-ons: GApps, microG, Magisk and SuperSU',
                body:
                    'Open the Add-ons page to see the add-on state of a running Android. Install steps and remove steps open only after you confirm, and you can copy them. The steps are manual in this version. GApps and microG are creation-time choices and cannot be added to an existing Android. The GApps name shows its build, for example GApps (OpenGApps) on Android 4.4 to 11 or GApps (MindTheGapps) on Android 16 and 17. Magisk is the recommended root option for Android 7.0 and newer and needs a patched boot image. SuperSU is the older root option for Android 2.3 to 7.1 and needs a ZIP sideload in recovery. On Android 7.0 and 7.1 both work, but Magisk is recommended because it is still maintained. Add-ons that do not work on the Android version are grayed out under Unsupported on this Android Version.',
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
                    'Pocketdroid is free software under the GPL-3.0-or-later license. It uses QEMU, LineageOS, LineageOS TV and Android-x86/CM-x86 images. This app is AI-assisted and lightly reviewed by a human; read the license and test it in a sandbox first if you need strong safety.',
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
