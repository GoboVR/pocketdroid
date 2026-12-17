// SPDX-License-Identifier: GPL-3.0-or-later
//! "Check PC" page: host checks in plain words.

import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../models.dart';
import '../widgets/common.dart';

class DoctorPage extends StatelessWidget {
  const DoctorPage({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final report = controller.doctor;
    final info = controller.info;
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(28, 24, 28, 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 900),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageHeader(
                title: 'Check PC',
                subtitle:
                    'Check that this PC has what Android needs. Fix FAIL lines first.',
                actions: [
                  OutlinedButton.icon(
                    onPressed: controller.busy ? null : controller.refreshDoctor,
                    icon: const Icon(Icons.refresh),
                    label: const Text('Check again'),
                  ),
                ],
              ),
              const SizedBox(height: 20),
              if (controller.loading && report == null)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 48),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (report == null)
                ErrorBanner(
                  message: controller.error ?? 'Could not check this PC.',
                  onRetry: controller.initialize,
                )
              else ...[
                _SummaryCard(report: report),
                const SizedBox(height: 16),
                ...report.checks.map(
                  (check) => Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: _CheckCard(check: check),
                  ),
                ),
              ],
              if (info != null) ...[
                const SizedBox(height: 20),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(18),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Pocketdroid on this PC',
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 12),
                        _InfoRow(label: 'Version', value: info.version),
                        _InfoRow(label: 'Backend', value: info.backend),
                        _InfoRow(label: 'Data folder', value: info.dataDir),
                        _InfoRow(label: 'Cache', value: info.cacheDir),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _SummaryCard extends StatelessWidget {
  const _SummaryCard({required this.report});

  final DoctorReport report;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final good = report.ready;
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: good
            ? scheme.primaryContainer
            : scheme.errorContainer,
        borderRadius: BorderRadius.circular(14),
      ),
      child: Row(
        children: [
          Icon(
            good ? Icons.check_circle : Icons.error_outline,
            color: good ? scheme.onPrimaryContainer : scheme.onErrorContainer,
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Text(
              good
                  ? 'This PC is ready. You can create and start Androids.'
                  : 'Some things need fixing before Android can run well. See the FAIL lines below.',
              style: TextStyle(
                color: good
                    ? scheme.onPrimaryContainer
                    : scheme.onErrorContainer,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _CheckCard extends StatelessWidget {
  const _CheckCard({required this.check});

  final HostCheck check;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final IconData icon;
    final Color color;
    if (check.ok) {
      icon = Icons.check_circle;
      color = scheme.primary;
    } else if (check.fatal) {
      icon = Icons.cancel;
      color = scheme.error;
    } else {
      icon = Icons.warning_amber_rounded;
      color = scheme.tertiary;
    }
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(icon, color: color),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          check.title,
                          style: theme.textTheme.titleSmall,
                        ),
                      ),
                      Text(
                        check.ok
                            ? 'OK'
                            : check.fatal
                            ? 'FAIL'
                            : 'WARN',
                        style: TextStyle(
                          color: color,
                          fontWeight: FontWeight.w700,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 4),
                  Text(check.detail),
                  if (check.fix != null && check.fix!.isNotEmpty) ...[
                    const SizedBox(height: 10),
                    Container(
                      width: double.infinity,
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainerHighest,
                        borderRadius: BorderRadius.circular(10),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            check.ok ? 'Tip' : 'How to fix',
                            style: theme.textTheme.labelMedium?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          const SizedBox(height: 4),
                          SelectableText(check.fix!),
                        ],
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _InfoRow extends StatelessWidget {
  const _InfoRow({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 120,
            child: Text(
              label,
              style: TextStyle(color: scheme.onSurfaceVariant),
            ),
          ),
          Expanded(child: SelectableText(value)),
        ],
      ),
    );
  }
}
