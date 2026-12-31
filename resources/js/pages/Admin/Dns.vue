<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type ProviderRow = {
    id: number;
    name: string;
    driver: string;
    endpoint: string | null;
    status: string;
    has_api_key: boolean;
    zones_count: number;
};

type ProviderWarning = {
    provider_id: number;
    name: string;
    status: string;
    message: string;
    edit_url: string;
};

type ZoneRow = {
    id: number;
    name: string;
    provider_name: string | null;
    status: string;
};

type SyncLogRow = {
    id: number;
    zone_name: string | null;
    status: string;
    message: string | null;
    synced_at: string | null;
    created_at: string;
};

const props = defineProps<{
    providers: ProviderRow[];
    warnings: ProviderWarning[];
    zones: ZoneRow[];
    syncLogs: SyncLogRow[];
    drivers: string[];
    canManage: boolean;
}>();

const t = useTranslator();
const requestedEdit = typeof window !== 'undefined' ? Number(new URLSearchParams(window.location.search).get('edit')) : NaN;
const editingId = ref<number | null>(
    Number.isInteger(requestedEdit) && props.providers.some((provider) => provider.id === requestedEdit) ? requestedEdit : null,
);
const editingProvider = computed(() => props.providers.find((provider) => provider.id === editingId.value) ?? null);

function toggleEdit(id: number) {
    editingId.value = editingId.value === id ? null : id;
}

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'active' || status === 'completed') return 'success';
    if (status === 'pending' || status === 'failed' || status === 'inactive') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('DNS')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('DNS providers') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Manage PowerDNS providers and review zone sync status.') }}</p>
        </header>

        <section v-if="props.canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Add a DNS provider') }}</h2>
            <Form action="/admin/dns/providers" method="post" class="grid gap-3 sm:grid-cols-4" v-slot="{ errors, processing }">
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Name') }}</label>
                    <input name="name" placeholder="Internal PowerDNS" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.name" class="text-xs text-red-600">{{ errors.name }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Driver') }}</label>
                    <select name="driver" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option v-for="driver in props.drivers" :key="driver" :value="driver">{{ driver }}</option>
                    </select>
                    <p v-if="errors.driver" class="text-xs text-red-600">{{ errors.driver }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Endpoint') }}</label>
                    <input name="endpoint" placeholder="http://127.0.0.1:8081" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.endpoint" class="text-xs text-red-600">{{ errors.endpoint }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('API key') }}</label>
                    <input name="api_key" type="password" autocomplete="new-password" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.api_key" class="text-xs text-red-600">{{ errors.api_key }}</p>
                </div>
                <div class="sm:col-span-4">
                    <Button type="submit" :disabled="processing">{{ t('Add provider') }}</Button>
                </div>
            </Form>
        </section>

        <section
            v-if="props.warnings.length > 0"
            role="alert"
            class="mb-8 rounded-xl border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900 shadow-xs"
        >
            <h2 class="mb-2 text-sm font-semibold">
                {{ t('DNS provider warnings (:count)', { count: props.warnings.length }) }}
            </h2>
            <ul class="list-inside list-disc space-y-1">
                <li v-for="warning in props.warnings" :key="warning.provider_id" class="flex flex-wrap items-center justify-between gap-2">
                    <span>{{ warning.message }}</span>
                    <a v-if="props.canManage" :href="warning.edit_url" class="font-medium underline underline-offset-2 hover:text-amber-700">
                        {{ t('Edit provider') }}
                    </a>
                </li>
            </ul>
        </section>

        <EmptyState
            v-if="props.providers.length === 0"
            :title="t('No DNS providers yet')"
            :description="t('Add a PowerDNS provider to synchronize DNS zones.')"
        />

        <section v-else class="mb-8 overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Driver') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Endpoint') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('API key') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Zones') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="provider in props.providers" :key="provider.id">
                            <td class="px-6 py-4 font-medium text-zinc-900">{{ provider.name }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">{{ provider.driver }}</td>
                            <td class="px-6 py-4 font-mono text-xs">{{ provider.endpoint ?? '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(provider.status)">{{ provider.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                {{ provider.has_api_key ? t('Configured') : t('Not set') }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap tabular-nums">{{ provider.zones_count }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <div v-if="props.canManage" class="flex flex-wrap items-center gap-1">
                                    <Button type="button" variant="secondary" @click="toggleEdit(provider.id)">
                                        {{ editingId === provider.id ? t('Close') : t('Edit') }}
                                    </Button>
                                    <Form :action="`/admin/dns/providers/${provider.id}/delete`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
                                    </Form>
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>

        <section
            v-if="props.canManage && editingProvider"
            class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs"
        >
            <div class="grid gap-5 lg:grid-cols-2">
                <div>
                    <h3 class="mb-3 text-sm font-semibold text-zinc-900">
                        {{ t('Edit provider') }}: {{ editingProvider.name }}
                    </h3>
                    <Form :action="`/admin/dns/providers/${editingProvider.id}/update`" method="post" class="grid gap-3 sm:grid-cols-2" v-slot="{ errors, processing }">
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Name') }}</label>
                            <input :value="editingProvider.name" name="name" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.name" class="text-xs text-red-600">{{ errors.name }}</p>
                        </div>
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Driver') }}</label>
                            <select name="driver" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                                <option v-for="driver in props.drivers" :key="driver" :value="driver" :selected="driver === editingProvider.driver">
                                    {{ driver }}
                                </option>
                            </select>
                            <p v-if="errors.driver" class="text-xs text-red-600">{{ errors.driver }}</p>
                        </div>
                        <div class="space-y-1 sm:col-span-2">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Endpoint') }}</label>
                            <input :value="editingProvider.endpoint ?? ''" name="endpoint" placeholder="http://127.0.0.1:8081" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.endpoint" class="text-xs text-red-600">{{ errors.endpoint }}</p>
                        </div>
                        <div class="space-y-1 sm:col-span-2">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('New API key (optional)') }}</label>
                            <input
                                name="api_key"
                                type="password"
                                autocomplete="new-password"
                                placeholder="Leave blank to keep the current key"
                                class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                            />
                            <p v-if="errors.api_key" class="text-xs text-red-600">{{ errors.api_key }}</p>
                        </div>
                        <div class="sm:col-span-2">
                            <Button type="submit" :disabled="processing">{{ t('Save provider') }}</Button>
                        </div>
                    </Form>
                </div>
                <div>
                    <h3 class="mb-3 text-sm font-semibold text-zinc-900">{{ t('Rotate API key') }}</h3>
                    <p class="mb-3 text-xs text-zinc-600">
                        {{ t('Replace the stored API key with a new key. The current key stays active until you submit a new one.') }}
                    </p>
                    <Form :action="`/admin/dns/providers/${editingProvider.id}/rotate-key`" method="post" class="flex flex-wrap items-end gap-3" v-slot="{ errors, processing }">
                        <div class="min-w-56 flex-1 space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('New API key') }}</label>
                            <input name="api_key" type="password" autocomplete="new-password" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.api_key" class="text-xs text-red-600">{{ errors.api_key }}</p>
                        </div>
                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Rotate key') }}</Button>
                    </Form>
                </div>
            </div>
        </section>

        <section class="mb-8 overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="border-b border-zinc-100 px-5 py-4">
                <h2 class="text-base font-semibold">{{ t('DNS zones') }}</h2>
            </div>
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Zone') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Provider') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="zone in props.zones" :key="zone.id">
                            <td class="px-6 py-4 font-mono text-xs">{{ zone.name }}</td>
                            <td class="px-6 py-4">{{ zone.provider_name ?? '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(zone.status)">{{ zone.status }}</Badge>
                            </td>
                        </tr>
                        <tr v-if="props.zones.length === 0">
                            <td colspan="3" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No DNS zones yet.') }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>

        <section class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="border-b border-zinc-100 px-5 py-4">
                <h2 class="text-base font-semibold">{{ t('Sync log') }}</h2>
            </div>
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Zone') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Message') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Time') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="log in props.syncLogs" :key="log.id">
                            <td class="px-6 py-4 font-mono text-xs">{{ log.zone_name ?? '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(log.status)">{{ log.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 text-xs text-zinc-600">{{ log.message ?? '—' }}</td>
                            <td class="px-6 py-4 text-xs whitespace-nowrap text-zinc-500">{{ log.synced_at ?? log.created_at }}</td>
                        </tr>
                        <tr v-if="props.syncLogs.length === 0">
                            <td colspan="4" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No sync logs yet.') }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
