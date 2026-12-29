<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type LimitRow = { resource: string; limit_value: number };

type PlanRow = {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    price_cents: number;
    currency: string;
    billing_cycle: string;
    status: string;
    limits: LimitRow[];
    active_subscriptions: number;
};

type InvoiceRow = {
    id: number;
    number: string;
    tenant: string;
    amount_cents: number;
    currency: string;
    status: string;
    issued_at: string;
    due_at: string | null;
    paid_at: string | null;
};

const props = defineProps<{
    plans: PlanRow[];
    invoices: InvoiceRow[];
    canManagePlans: boolean;
    canManageBilling: boolean;
}>();

const t = useTranslator();

function limit(plan: PlanRow, resource: string): number {
    return plan.limits.find((row) => row.resource === resource)?.limit_value ?? 0;
}
function money(cents: number, currency: string): string {
    return `${(cents / 100).toFixed(2)} ${currency}`;
}
</script>

<template>
    <PanelLayout :title="t('Billing')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Billing and plans') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Manage hosting plans, invoices and payments.') }}</p>
        </header>

        <section v-if="props.canManagePlans" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a plan') }}</h2>
            <Form action="/admin/plans" method="post" class="grid gap-3 sm:grid-cols-3" v-slot="{ errors, processing }">
                <input name="name" placeholder="Starter" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="slug" placeholder="starter" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="description" placeholder="Small sites" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="price_cents" type="number" min="0" value="0" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="currency" value="USD" maxlength="3" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <select name="billing_cycle" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                    <option value="monthly">monthly</option>
                    <option value="yearly">yearly</option>
                </select>
                <input name="max_websites" type="number" min="0" value="10" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="max_databases" type="number" min="0" value="5" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="max_processes" type="number" min="0" value="5" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <input name="max_cron_jobs" type="number" min="0" value="20" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                <div class="sm:col-span-3">
                    <p v-for="(message, field) in errors" :key="field" class="text-xs text-red-600">{{ message }}</p>
                    <Button type="submit" :disabled="processing">{{ t('Create plan') }}</Button>
                </div>
            </Form>
        </section>

        <section class="mb-8 space-y-4">
            <h2 class="text-base font-semibold">{{ t('Plans') }}</h2>
            <article v-for="plan in props.plans" :key="plan.id" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h3 class="text-lg font-semibold">{{ plan.name }} <span class="text-sm font-normal text-zinc-500">({{ plan.slug }})</span></h3>
                        <p class="text-sm text-zinc-600">{{ money(plan.price_cents, plan.currency) }} / {{ plan.billing_cycle }} · {{ plan.active_subscriptions }} {{ t('active subscriptions') }}</p>
                    </div>
                    <Badge :variant="plan.status === 'active' ? 'success' : 'neutral'">{{ plan.status }}</Badge>
                </div>
                <Form
                    v-if="props.canManagePlans"
                    :action="`/admin/plans/${plan.id}/update`"
                    method="post"
                    class="grid gap-3 sm:grid-cols-4"
                    v-slot="{ processing }"
                >
                    <input name="name" :value="plan.name" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="slug" :value="plan.slug" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="description" :value="plan.description ?? ''" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="price_cents" type="number" min="0" :value="plan.price_cents" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="currency" :value="plan.currency" maxlength="3" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <select name="billing_cycle" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="monthly" :selected="plan.billing_cycle === 'monthly'">monthly</option>
                        <option value="yearly" :selected="plan.billing_cycle === 'yearly'">yearly</option>
                    </select>
                    <select name="status" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="active" :selected="plan.status === 'active'">active</option>
                        <option value="archived" :selected="plan.status === 'archived'">archived</option>
                    </select>
                    <input name="max_websites" type="number" min="0" :value="limit(plan, 'max_websites')" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="max_databases" type="number" min="0" :value="limit(plan, 'max_databases')" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="max_processes" type="number" min="0" :value="limit(plan, 'max_processes')" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <input name="max_cron_jobs" type="number" min="0" :value="limit(plan, 'max_cron_jobs')" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <div class="flex gap-2">
                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save') }}</Button>
                    </div>
                </Form>
                <Form v-if="props.canManagePlans" :action="`/admin/plans/${plan.id}/delete`" method="post" class="mt-3" v-slot="{ processing }">
                    <Button type="submit" variant="ghost" :disabled="processing || plan.active_subscriptions > 0">{{ t('Delete plan') }}</Button>
                </Form>
            </article>
        </section>

        <section class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="border-b border-zinc-100 px-5 py-4">
                <h2 class="text-base font-semibold">{{ t('Invoices') }}</h2>
            </div>
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Number') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Tenant') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Amount') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="invoice in props.invoices" :key="invoice.id">
                            <td class="px-6 py-4 font-mono text-xs">{{ invoice.number }}</td>
                            <td class="px-6 py-4">{{ invoice.tenant }}</td>
                            <td class="px-6 py-4">{{ money(invoice.amount_cents, invoice.currency) }}</td>
                            <td class="px-6 py-4"><Badge :variant="invoice.status === 'paid' ? 'success' : 'warning'">{{ invoice.status }}</Badge></td>
                            <td class="px-6 py-4">
                                <Form v-if="props.canManageBilling && invoice.status !== 'paid'" :action="`/admin/invoices/${invoice.id}/pay`" method="post" class="flex flex-wrap gap-2" v-slot="{ processing }">
                                    <input name="method" value="manual" class="w-28 rounded-lg border border-zinc-300 px-2 py-1 text-xs" />
                                    <input name="reference" placeholder="reference" class="w-36 rounded-lg border border-zinc-300 px-2 py-1 text-xs" />
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Mark paid') }}</Button>
                                </Form>
                            </td>
                        </tr>
                        <tr v-if="props.invoices.length === 0">
                            <td colspan="5" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No invoices yet.') }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
