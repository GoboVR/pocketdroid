// SPDX-License-Identifier: GPL-3.0-or-later
//! Main window layout with navigation.

import 'package:material_ui/material_ui.dart';

import 'app_controller.dart';
import 'pages/addons_page.dart';
import 'pages/apps_page.dart';
import 'pages/doctor_page.dart';
import 'pages/help_page.dart';
import 'pages/instances_page.dart';
import 'pages/settings_page.dart';

enum AppSection { instances, apps, addons, doctor, settings, help }

class AppShell extends StatefulWidget {
  const AppShell({super.key, required this.controller});

  final AppController controller;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  AppSection _section = AppSection.instances;

  @override
  void initState() {
    super.initState();
    final c = widget.controller;
    if (!c.initialized && !c.loading) {
      c.initialize();
    }
  }

  Widget _page() {
    switch (_section) {
      case AppSection.instances:
        return InstancesPage(controller: widget.controller);
      case AppSection.apps:
        return AppsPage(controller: widget.controller);
      case AppSection.addons:
        return AddonsPage(controller: widget.controller);
      case AppSection.doctor:
        return DoctorPage(controller: widget.controller);
      case AppSection.settings:
        return SettingsPage(controller: widget.controller);
      case AppSection.help:
        return const HelpPage();
    }
  }

  @override
  Widget build(BuildContext context) {
    final width = MediaQuery.sizeOf(context).width;
    final page = _page();
    if (width < 760) {
      return Scaffold(
        body: SafeArea(child: page),
        bottomNavigationBar: NavigationBar(
          selectedIndex: _section.index,
          onDestinationSelected: (i) =>
              setState(() => _section = AppSection.values[i]),
          destinations: const [
            NavigationDestination(
              icon: Icon(Icons.phone_android),
              label: 'Androids',
            ),
            NavigationDestination(icon: Icon(Icons.apps), label: 'Apps'),
            NavigationDestination(
              icon: Icon(Icons.extension),
              label: 'Add-ons',
            ),
            NavigationDestination(
              icon: Icon(Icons.health_and_safety),
              label: 'Check PC',
            ),
            NavigationDestination(icon: Icon(Icons.tune), label: 'Settings'),
            NavigationDestination(icon: Icon(Icons.help_outline), label: 'Help'),
          ],
        ),
      );
    }
    return Scaffold(
      body: SafeArea(
        child: Row(
          children: [
            NavigationRail(
              selectedIndex: _section.index,
              onDestinationSelected: (i) =>
                  setState(() => _section = AppSection.values[i]),
              labelType: NavigationRailLabelType.all,
              leading: Padding(
                padding: const EdgeInsets.only(top: 8, bottom: 12),
                child: _BrandMark(compact: width < 1100),
              ),
              destinations: const [
                NavigationRailDestination(
                  icon: Icon(Icons.phone_android_outlined),
                  selectedIcon: Icon(Icons.phone_android),
                  label: Text('Androids'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.apps_outlined),
                  selectedIcon: Icon(Icons.apps),
                  label: Text('Apps'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.extension_outlined),
                  selectedIcon: Icon(Icons.extension),
                  label: Text('Add-ons'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.health_and_safety_outlined),
                  selectedIcon: Icon(Icons.health_and_safety),
                  label: Text('Check PC'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.tune_outlined),
                  selectedIcon: Icon(Icons.tune),
                  label: Text('Settings'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.help_outline),
                  selectedIcon: Icon(Icons.help),
                  label: Text('Help'),
                ),
              ],
            ),
            const VerticalDivider(width: 1),
            Expanded(
              child: Column(
                children: [
                  _TopBar(controller: widget.controller),
                  Expanded(child: page),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _BrandMark extends StatelessWidget {
  const _BrandMark({required this.compact});

  final bool compact;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    if (compact) {
      return Icon(Icons.android, color: scheme.primary, size: 30);
    }
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.android, color: scheme.primary, size: 28),
          const SizedBox(width: 6),
          Text(
            'Pocketdroid',
            style: Theme.of(
              context,
            ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
          ),
        ],
      ),
    );
  }
}

class _TopBar extends StatelessWidget {
  const _TopBar({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      height: 56,
      padding: const EdgeInsets.symmetric(horizontal: 20),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: scheme.outlineVariant)),
      ),
      child: Row(
        children: [
          Text(
            'Pocketdroid',
            style: Theme.of(
              context,
            ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
          ),
          const Spacer(),
          if (controller.loading)
            const SizedBox(
              width: 18,
              height: 18,
              child: CircularProgressIndicator(strokeWidth: 2),
            )
          else
            Tooltip(
              message: 'Refresh',
              child: IconButton(
                onPressed: controller.busy ? null : controller.refreshAll,
                icon: const Icon(Icons.refresh),
              ),
            ),
        ],
      ),
    );
  }
}
