<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type RecordRow = {
    id: number;
    name: string;
    record_type: string;
    content: string;
    ttl: number;
    priority: number | null;
};

type ZoneRow = {
    id: number;
    domain_id: number;
    name: string;
    provider_id: number | null;
    provider_name: string | null;
    status: string;
    records: RecordRow[];
};

type DomainRow = { id: number; name: string };
type ProviderOption = { id: number; name: string; driver: string };

const props = defineProps<{
    website: number;
    domains: DomainRow[];
    zones: ZoneRow[];
    providers: ProviderOption[];
    canManage: boolean;
}>();

const t = useTranslator();

const recordTypes = ['A', 'AAAA', 'CNAME', 'MX', 'TXT', 'NS'];

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'active') return 'success';
    if (status === 'pending') return 'warning';
    if (status === 'failed') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('DNS')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('DNS') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Manage DNS zones and records for this website.') }}</p>
                <p class="mt-1 text-xs text-zinc-500">
                    {{ t('Sync only deletes records that this panel synced before. Records added directly in PowerDNS stay unchanged.') }}
                </p>
            </div>
            <Link :href="`/websites`" class="text-sm font-medium text-indigo-600 hover:text-indigo-700">{{ t('Back to websites') }}</Link>
        </header>

        <section v-if="props.canManage && props.domains.length > 0" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a DNS zone') }}</h2>
            <Form :action="`/websites/${props.website}/dns/zones`" method="post" class="flex flex-wrap items-end gap-4" v-slot="{ errors, processing }">
                <div class="space-y-1">
                    <label for="domain_id" class="block text-sm font-medium text-zinc-800">{{ t('Domain') }}</label>
                    <select id="domain_id" name="domain_id" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option v-for="domain in props.domains" :key="domain.id" :value="domain.id">{{ domain.name }}</option>
                    </select>
                    <p v-if="errors.domain_id" class="mt-1 text-xs text-red-600">{{ errors.domain_id }}</p>
                </div>
                <div class="space-y-1">
                    <label for="provider_id" class="block text-sm font-medium text-zinc-800">{{ t('DNS provider') }}</label>
                    <select id="provider_id" name="provider_id" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="">{{ t('Automatic (PowerDNS)') }}</option>
                        <option v-for="provider in props.providers" :key="provider.id" :value="provider.id">
                            {{ provider.name }} ({{ provider.driver }})
                        </option>
                    </select>
                    <p v-if="errors.provider_id" class="mt-1 text-xs text-red-600">{{ errors.provider_id }}</p>
                </div>
                <Button type="submit" :disabled="processing">{{ t('Create zone') }}</Button>
            </Form>
        </section>

        <EmptyState
            v-if="props.zones.length === 0"
            :title="t('No DNS zones yet')"
            :description="t('Create a DNS zone for a domain to manage its records.')"
        />

        <section v-else class="space-y-5">
            <article v-for="zone in props.zones" :key="zone.id" class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                <div class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-100 p-5">
                    <div>
                        <div class="flex items-center gap-2">
                            <h2 class="text-lg font-semibold">{{ zone.name }}</h2>
                            <Badge :variant="statusVariant(zone.status)">{{ zone.status }}</Badge>
                        </div>
                        <p class="mt-1 text-xs text-zinc-500">
                            {{ zone.provider_name ?? t('Automatic (PowerDNS)') }}
                        </p>
                    </div>
                    <div v-if="props.canManage" class="flex flex-wrap gap-2">
                        <Form :action="`/dns-zones/${zone.id}/sync`" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="secondary" :disabled="processing">{{ t('Sync zone') }}</Button>
                        </Form>
                        <Form :action="`/dns-zones/${zone.id}/delete`" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete zone') }}</Button>
                        </Form>
                    </div>
                </div>

                <div v-if="props.canManage" class="border-b border-zinc-100 p-5">
                    <h3 class="mb-3 text-sm font-semibold">{{ t('Add a record') }}</h3>
                    <Form :action="`/dns-zones/${zone.id}/records`" method="post" class="grid gap-3 sm:grid-cols-5" v-slot="{ errors, processing }">
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Name') }}</label>
                            <input name="name" placeholder="@" value="@" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.name" class="text-xs text-red-600">{{ errors.name }}</p>
                        </div>
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Type') }}</label>
                            <select name="record_type" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                                <option v-for="type in recordTypes" :key="type" :value="type">{{ type }}</option>
                            </select>
                            <p v-if="errors.record_type" class="text-xs text-red-600">{{ errors.record_type }}</p>
                        </div>
                        <div class="space-y-1 sm:col-span-2">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Content') }}</label>
                            <input name="content" placeholder="203.0.113.10" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.content" class="text-xs text-red-600">{{ errors.content }}</p>
                        </div>
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('TTL') }}</label>
                            <input name="ttl" type="number" min="60" max="86400" value="300" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.ttl" class="text-xs text-red-600">{{ errors.ttl }}</p>
                        </div>
                        <div class="space-y-1">
                            <label class="block text-xs font-medium text-zinc-600">{{ t('Priority') }}</label>
                            <input name="priority" type="number" min="0" max="65535" placeholder="10" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                            <p v-if="errors.priority" class="text-xs text-red-600">{{ errors.priority }}</p>
                        </div>
                        <div class="sm:col-span-4">
                            <Button type="submit" :disabled="processing">{{ t('Add record') }}</Button>
                        </div>
                    </Form>
                </div>

                <div class="overflow-x-auto">
                    <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                        <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                            <tr>
                                <th class="px-6 py-3 text-start">{{ t('Name') }}</th>
                                <th class="px-6 py-3 text-start">{{ t('Type') }}</th>
                                <th class="px-6 py-3 text-start">{{ t('Content') }}</th>
                                <th class="px-6 py-3 text-start">{{ t('TTL') }}</th>
                                <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-zinc-100">
                            <tr v-for="record in zone.records" :key="record.id">
                                <td class="px-6 py-4 font-mono text-xs whitespace-nowrap">{{ record.name }}</td>
                                <td class="px-6 py-4 whitespace-nowrap">{{ record.record_type }}</td>
                                <td class="px-6 py-4 font-mono text-xs">
                                    {{ record.content }}<span v-if="record.priority != null" class="text-zinc-500"> · {{ t('Priority') }} {{ record.priority }}</span>
                                </td>
                                <td class="px-6 py-4 whitespace-nowrap tabular-nums">{{ record.ttl }}</td>
                                <td class="px-6 py-4 whitespace-nowrap">
                                    <Form v-if="props.canManage" :action="`/dns-records/${record.id}/delete`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
                                    </Form>
                                </td>
                            </tr>
                            <tr v-if="zone.records.length === 0">
                                <td colspan="5" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No records yet.') }}</td>
                            </tr>
                        </tbody>
                    </table>
                </div>
            </article>
        </section>
    </PanelLayout>
</template>
