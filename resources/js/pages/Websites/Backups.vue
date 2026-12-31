<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import Input from '../../components/ui/Input.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type BackupRow = {
    id: number;
    name: string;
    status: string;
    size_bytes: number | null;
    encrypted: boolean;
    restored_at: string | null;
    created_at: string;
};

const props = defineProps<{ website: number; backups: BackupRow[] }>();
const t = useTranslator();

function formatBytes(bytes: number | null): string {
    if (bytes === null) return '—';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' | 'danger' {
    if (status === 'completed') return 'success';
    if (status === 'pending') return 'warning';
    if (status === 'failed') return 'danger';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Backups')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Backups') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Create and restore website file backups.') }}</p>
            </div>
            <Link :href="`/websites`" class="text-sm font-medium text-indigo-600 hover:text-indigo-700">{{ t('Back to websites') }}</Link>
        </header>

        <section class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a backup') }}</h2>
            <Form :action="`/websites/${props.website}/backups`" method="post" class="flex flex-wrap items-end gap-4" v-slot="{ errors, processing }">
                <div class="min-w-64 flex-1">
                    <Input name="name" :label="t('Backup name')" placeholder="before-update" />
                    <p v-if="errors.name" class="mt-1 text-xs text-red-600">{{ errors.name }}</p>
                </div>
                <Button type="submit" :disabled="processing">{{ t('Create backup') }}</Button>
            </Form>
        </section>

        <EmptyState v-if="backups.length === 0" :title="t('No backups yet')" :description="t('Create a backup before a deploy or update.')" />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Size') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Created') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="backup in backups" :key="backup.id">
                            <td class="px-6 py-4">
                                <p class="font-medium text-zinc-900">{{ backup.name }}</p>
                                <p class="text-xs text-zinc-500">
                                    {{ backup.encrypted ? t('Encrypted') : t('On node') }}
                                    <span v-if="backup.restored_at"> · {{ t('Restored') }} {{ backup.restored_at }}</span>
                                </p>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(backup.status)">{{ backup.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">{{ formatBytes(backup.size_bytes) }}</td>
                            <td class="px-6 py-4 text-xs whitespace-nowrap text-zinc-500">{{ backup.created_at }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <div class="flex flex-wrap gap-2">
                                    <a :href="`/backups/${backup.id}/download`" class="inline-flex h-9 items-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 ring-1 ring-zinc-300 ring-inset hover:bg-zinc-50">
                                        {{ t('Download') }}
                                    </a>
                                    <Form :action="`/backups/${backup.id}/restore`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Restore') }}</Button>
                                    </Form>
                                    <Form :action="`/backups/${backup.id}/delete`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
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
