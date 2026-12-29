<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type LogRow = {
    id: string;
    source: string;
    level: string;
    message: string;
    created_at: string;
    job_kind: string | null;
    job_status: string | null;
};

const props = defineProps<{ website: number; logs: LogRow[] }>();
const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('Logs')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Logs') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Website events and recent node jobs.') }}</p>
            </div>
            <Link href="/websites" class="text-sm font-medium text-indigo-600 hover:text-indigo-700">{{ t('Back to websites') }}</Link>
        </header>

        <EmptyState v-if="props.logs.length === 0" :title="t('No log entries yet')" :description="t('Website and node job events will appear here.')" />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Time') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Source') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Level') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Message') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="log in props.logs" :key="log.id">
                            <td class="px-6 py-4 text-xs whitespace-nowrap text-zinc-500">{{ log.created_at || '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <span class="font-medium">{{ log.source }}</span>
                                <span v-if="log.job_kind" class="block font-mono text-xs text-zinc-500">{{ log.job_kind }}</span>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="log.level === 'error' ? 'danger' : 'neutral'">{{ log.level }}</Badge>
                            </td>
                            <td class="max-w-xl px-6 py-4 font-mono text-xs break-words whitespace-pre-wrap text-zinc-700">
                                {{ log.message }}
                                <span v-if="log.job_status" class="block text-zinc-400">{{ log.job_status }}</span>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
