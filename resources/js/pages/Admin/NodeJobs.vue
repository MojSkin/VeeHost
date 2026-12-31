<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type JobRow = {
    id: number;
    node_id: number;
    node_name: string | null;
    kind: string;
    status: string;
    attempts: number;
    max_attempts: number;
    available_at: string | null;
    completed_at: string | null;
    error: string | null;
    output: string | null;
    created_at: string;
};

type NodeOption = { id: number; name: string; status: string };

const props = defineProps<{
    jobs: JobRow[];
    nodes: NodeOption[];
    jobKinds: string[];
    canManage: boolean;
}>();

const t = useTranslator();

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'completed') return 'success';
    if (status === 'running') return 'accent';
    if (status === 'pending' || status === 'failed') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Node jobs')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Node jobs') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Run remote operations and review the job queue for every node.') }}</p>
        </header>

        <section v-if="props.canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Queue a remote operation') }}</h2>
            <Form action="/admin/node-jobs" method="post" class="grid gap-3 sm:grid-cols-4" v-slot="{ errors, processing }">
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Node') }}</label>
                    <select name="node_id" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option v-for="node in props.nodes" :key="node.id" :value="node.id">
                            {{ node.name }} ({{ node.status }})
                        </option>
                    </select>
                    <p v-if="errors.node_id" class="text-xs text-red-600">{{ errors.node_id }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Operation') }}</label>
                    <select name="kind" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option v-for="kind in props.jobKinds" :key="kind" :value="kind">{{ kind }}</option>
                    </select>
                    <p v-if="errors.kind" class="text-xs text-red-600">{{ errors.kind }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Delay (minutes)') }}</label>
                    <input name="delay_minutes" type="number" min="0" max="1440" value="0" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.delay_minutes" class="text-xs text-red-600">{{ errors.delay_minutes }}</p>
                </div>
                <div class="flex items-end">
                    <Button type="submit" :disabled="processing">{{ t('Queue job') }}</Button>
                </div>
            </Form>
        </section>

        <EmptyState
            v-if="props.jobs.length === 0"
            :title="t('No node jobs yet')"
            :description="t('Queue a connectivity check or deploy a website with a node to create jobs.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Job') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Node') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Operation') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Attempts') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Scheduled') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="job in props.jobs" :key="job.id">
                            <td class="px-6 py-4 align-top">
                                <p class="font-mono text-xs">#{{ job.id }}</p>
                                <p class="mt-1 text-xs text-zinc-500">{{ job.created_at }}</p>
                            </td>
                            <td class="px-6 py-4 align-top whitespace-nowrap">{{ job.node_name ?? `#${job.node_id}` }}</td>
                            <td class="px-6 py-4 align-top font-mono text-xs">{{ job.kind }}</td>
                            <td class="px-6 py-4 align-top">
                                <Badge :variant="statusVariant(job.status)">{{ job.status }}</Badge>
                                <p v-if="job.error" class="mt-1 max-w-xs text-xs break-words text-zinc-500">{{ job.error }}</p>
                            </td>
                            <td class="px-6 py-4 align-top tabular-nums">{{ job.attempts }}/{{ job.max_attempts }}</td>
                            <td class="px-6 py-4 align-top text-xs text-zinc-500">{{ job.available_at ?? job.completed_at ?? '—' }}</td>
                            <td class="px-6 py-4 align-top whitespace-nowrap">
                                <Form v-if="props.canManage && job.status === 'failed'" :action="`/admin/node-jobs/${job.id}/retry`" method="post" v-slot="{ processing }">
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Retry') }}</Button>
                                </Form>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
