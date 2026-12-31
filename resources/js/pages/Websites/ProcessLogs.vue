<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type ProcessLogRow = {
    id: number;
    kind: string;
    status: string;
    output: string | null;
    error: string | null;
};

const props = defineProps<{ website: number; logs: ProcessLogRow[] }>();
const t = useTranslator();

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'completed') return 'success';
    if (status === 'running') return 'accent';
    if (status === 'failed') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Process logs')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Process logs') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Recent process jobs and their output for this website.') }}</p>
            </div>
            <Link href="/websites" class="text-sm font-medium text-indigo-600 hover:text-indigo-700">{{ t('Back to websites') }}</Link>
        </header>

        <EmptyState
            v-if="props.logs.length === 0"
            :title="t('No process logs yet')"
            :description="t('Process jobs will appear here after the application process runs.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Job') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Operation') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Output') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="log in props.logs" :key="log.id">
                            <td class="px-6 py-4 font-mono text-xs whitespace-nowrap">#{{ log.id }}</td>
                            <td class="px-6 py-4 font-mono text-xs whitespace-nowrap">{{ log.kind }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(log.status)">{{ log.status }}</Badge>
                            </td>
                            <td class="max-w-xl px-6 py-4 font-mono text-xs break-words whitespace-pre-wrap text-zinc-700">
                                {{ log.error ?? log.output ?? '—' }}
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
