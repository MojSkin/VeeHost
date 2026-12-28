<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type NodeRow = {
    id: number;
    name: string;
    hostname: string | null;
    ip_address: string | null;
    status: string;
    last_seen_at: string | null;
    cpu_percent: number | null;
    memory_percent: number | null;
    disk_percent: number | null;
};

const props = defineProps<{ nodes: NodeRow[] }>();

const t = useTranslator();

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'online') return 'success';
    if (status === 'pending') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Nodes')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Nodes') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Server nodes registered with the control plane.') }}</p>
        </header>

        <EmptyState
            v-if="nodes.length === 0"
            :title="t('No nodes yet')"
            :description="t('Register a node with veehost:register-node.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Host') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Last seen') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('CPU') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Memory') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Disk') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="node in nodes" :key="node.id" class="hover:bg-zinc-50/60">
                            <td class="px-6 py-4 font-medium whitespace-nowrap text-zinc-900">{{ node.name }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(node.status)">{{ node.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600">
                                {{ node.hostname ?? '—' }}<span v-if="node.ip_address"> ({{ node.ip_address }})</span>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ node.last_seen_at ? new Date(node.last_seen_at).toLocaleString() : '—' }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ node.cpu_percent != null ? node.cpu_percent + '%' : '—' }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ node.memory_percent != null ? node.memory_percent + '%' : '—' }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ node.disk_percent != null ? node.disk_percent + '%' : '—' }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <div class="flex gap-2">
                                    <Form
                                        :action="`/admin/nodes/${node.name}/rotate`"
                                        method="post"
                                        v-slot="{ processing }"
                                    >
                                        <Button type="submit" variant="secondary" :disabled="processing">{{
                                            t('Rotate token')
                                        }}</Button>
                                    </Form>
                                    <Form
                                        :action="`/admin/nodes/${node.name}/revoke`"
                                        method="post"
                                        v-slot="{ processing }"
                                    >
                                        <Button type="submit" variant="ghost" :disabled="processing">{{
                                            t('Revoke')
                                        }}</Button>
                                    </Form>
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
