<script setup lang="ts">
import Badge from '../../components/ui/Badge.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import Pagination from '../../components/ui/Pagination.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

type AuditLogRow = {
    id: number;
    action: string;
    description: string | null;
    actor_name: string | null;
    actor_email: string | null;
    created_at: string;
};

defineProps<{
    logs: AuditLogRow[];
    pagination: PaginationMeta;
}>();

const t = useTranslator();

function timestamp(value: string) {
    const date = new Date(value);

    return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}
</script>

<template>
    <PanelLayout :title="t('Audit logs')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Audit logs') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Review important events and changes made on the platform.') }}
            </p>
        </header>

        <section class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <EmptyState
                v-if="logs.length === 0"
                :title="t('No audit entries yet')"
                :description="t('Events like sign-ins and security changes will appear here.')"
            />

            <div v-else class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Time') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Action') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Actor') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Description') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="log in logs" :key="log.id" class="align-top hover:bg-zinc-50/60">
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ timestamp(log.created_at) }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge variant="accent">{{ log.action }}</Badge>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <template v-if="log.actor_email">
                                    <p class="font-medium text-zinc-900">{{ log.actor_name ?? log.actor_email }}</p>
                                    <p class="text-xs text-zinc-500">{{ log.actor_email }}</p>
                                </template>
                                <span v-else class="text-zinc-500">{{ t('System') }}</span>
                            </td>
                            <td class="px-6 py-4 text-zinc-600">{{ log.description ?? '—' }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <Pagination :meta="pagination" path="/admin/audit-logs" />
        </section>
    </PanelLayout>
</template>
