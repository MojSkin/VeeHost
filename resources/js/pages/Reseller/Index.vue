<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type TenantUserRow = {
    id: number;
    name: string;
    email: string;
};

type TenantRow = {
    id: number;
    name: string;
    slug: string;
    status: string;
    owner_email: string | null;
    websites: number;
    users: TenantUserRow[];
};

const props = defineProps<{ tenants: TenantRow[]; canManage: boolean }>();

const t = useTranslator();

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'active') return 'success';
    if (status === 'suspended') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Reseller')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Reseller') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Manage customer tenants under your reseller account.') }}</p>
        </header>

        <section v-if="props.canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a customer tenant') }}</h2>
            <Form action="/reseller/tenants" method="post" class="grid gap-3 sm:grid-cols-4" v-slot="{ errors, processing }">
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Name') }}</label>
                    <input name="name" placeholder="Acme Hosting" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.name" class="text-xs text-red-600">{{ errors.name }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Slug') }}</label>
                    <input name="slug" placeholder="acme-hosting" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.slug" class="text-xs text-red-600">{{ errors.slug }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Owner email') }}</label>
                    <input name="owner_email" type="email" placeholder="owner@example.com" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.owner_email" class="text-xs text-red-600">{{ errors.owner_email }}</p>
                </div>
                <div class="flex items-end">
                    <Button type="submit" :disabled="processing">{{ t('Create tenant') }}</Button>
                </div>
            </Form>
        </section>

        <EmptyState
            v-if="props.tenants.length === 0"
            :title="t('No customer tenants yet')"
            :description="t('Create a tenant to manage websites for a customer.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Owner') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Members') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Websites') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="tenant in props.tenants" :key="tenant.id">
                            <td class="px-6 py-4">
                                <p class="font-medium text-zinc-900">{{ tenant.name }}</p>
                                <p class="text-xs text-zinc-500">{{ tenant.slug }}</p>
                            </td>
                            <td class="px-6 py-4 text-zinc-600">{{ tenant.owner_email ?? '—' }}</td>
                            <td class="px-6 py-4">
                                <ul v-if="tenant.users.length" class="space-y-1 text-xs">
                                    <li v-for="member in tenant.users" :key="member.id" class="flex flex-wrap items-center justify-between gap-2">
                                        <span class="text-zinc-700">{{ member.name }} <span class="text-zinc-500">{{ member.email }}</span></span>
                                        <Form v-if="props.canManage" :action="`/reseller/tenants/${tenant.id}/users/${member.id}/delete`" method="post" v-slot="{ processing }">
                                            <Button type="submit" variant="ghost" :disabled="processing">{{ t('Remove') }}</Button>
                                        </Form>
                                    </li>
                                </ul>
                                <p v-else class="text-xs text-zinc-400">—</p>
                                <Form v-if="props.canManage" :action="`/reseller/tenants/${tenant.id}/users`" method="post" class="mt-2 flex flex-wrap items-start gap-1" v-slot="{ errors, processing }">
                                    <div class="space-y-1">
                                        <input name="identifier" :placeholder="t('Email or name')" class="block w-40 rounded-lg border border-zinc-300 px-2 py-1 text-xs" />
                                        <p v-if="errors.identifier" class="text-xs text-red-600">{{ errors.identifier }}</p>
                                    </div>
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Add member') }}</Button>
                                </Form>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(tenant.status)">{{ tenant.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 tabular-nums">{{ tenant.websites }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <div v-if="props.canManage" class="flex gap-2">
                                    <Form v-if="tenant.status === 'active'" :action="`/reseller/tenants/${tenant.id}/suspend`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Suspend') }}</Button>
                                    </Form>
                                    <Form v-else :action="`/reseller/tenants/${tenant.id}/activate`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Activate') }}</Button>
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
