<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type MetricRow = {
    id: number;
    target: string;
    target_id: number;
    metric: string;
    value: number;
    recorded_at: string;
};

type AlertRow = {
    id: number;
    target: string;
    target_id: number;
    metric: string;
    severity: string;
    message: string;
    value: number;
    threshold: number;
    status: string;
    triggered_at: string;
};

defineProps<{ metrics: MetricRow[]; alerts: AlertRow[] }>();

const t = useTranslator();

function severityVariant(severity: string): 'neutral' | 'accent' | 'success' | 'warning' {
    return severity === 'critical' ? 'warning' : 'accent';
}
</script>

<template>
    <PanelLayout :title="t('Monitoring')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Monitoring') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('CPU, memory, disk and SSL expiry metrics.') }}</p>
        </header>

        <section class="mb-8">
            <h2 class="mb-3 text-lg font-semibold">{{ t('Alerts') }}</h2>
            <EmptyState
                v-if="alerts.length === 0"
                :title="t('No alerts')"
                :description="t('All monitored resources are within their thresholds.')"
            />
            <div v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Target') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Metric') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Severity') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Message') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="alert in alerts" :key="alert.id">
                            <td class="px-6 py-4 whitespace-nowrap">{{ alert.target }} #{{ alert.target_id }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">{{ alert.metric }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="severityVariant(alert.severity)">{{ alert.severity }}</Badge>
                            </td>
                            <td class="px-6 py-4">{{ alert.message }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <template v-if="alert.status === 'open'">
                                    <Form :action="`/admin/monitoring/alerts/${alert.id}/resolve`" method="post">
                                        <Button type="submit" variant="secondary">{{ t('Resolve') }}</Button>
                                    </Form>
                                </template>
                                <Badge v-else variant="success">{{ alert.status }}</Badge>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>

        <section>
            <h2 class="mb-3 text-lg font-semibold">{{ t('Metrics') }}</h2>
            <EmptyState
                v-if="metrics.length === 0"
                :title="t('No metrics yet')"
                :description="t('Metrics are collected from node heartbeats and the monitoring:collect command.')"
            />
            <div v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Target') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Metric') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Value') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Recorded at') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="metric in metrics" :key="metric.id">
                            <td class="px-6 py-4 whitespace-nowrap">{{ metric.target }} #{{ metric.target_id }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">{{ metric.metric }}</td>
                            <td class="px-6 py-4 whitespace-nowrap tabular-nums">{{ metric.value }}</td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600">
                                {{ new Date(metric.recorded_at).toLocaleString() }}
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
