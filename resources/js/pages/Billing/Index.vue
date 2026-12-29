<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type PlanOption = {
    id: number;
    name: string;
    description: string | null;
    price_cents: number;
    currency: string;
    billing_cycle: string;
    limits: [string, number][];
};

type InvoiceRow = {
    id: number;
    number: string;
    amount_cents: number;
    currency: string;
    status: string;
    issued_at: string;
    due_at: string | null;
    paid_at: string | null;
};

type UsageRow = {
    websites: number;
    max_websites: number;
    databases: number;
    max_databases: number;
    processes: number;
    max_processes: number;
    cron_jobs: number;
    max_cron_jobs: number;
};

const props = defineProps<{
    tenant: number;
    currentPlan: {
        subscription_id: number;
        status: string;
        plan_id: number;
        name: string;
        price_cents: number;
        currency: string;
        billing_cycle: string;
        limits: [string, number][];
    } | null;
    plans: PlanOption[];
    usage: UsageRow;
    invoices: InvoiceRow[];
    canManage: boolean;
}>();

const t = useTranslator();

function money(cents: number, currency: string): string {
    return `${(cents / 100).toFixed(2)} ${currency}`;
}
</script>

<template>
    <PanelLayout :title="t('Billing')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Billing') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Your plan, resource usage and invoices.') }}</p>
        </header>

        <section class="mb-8 grid gap-5 md:grid-cols-2">
            <div class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <h2 class="mb-2 text-base font-semibold">{{ t('Current plan') }}</h2>
                <template v-if="props.currentPlan">
                    <div class="flex items-center gap-2">
                        <p class="text-lg font-semibold">{{ props.currentPlan.name }}</p>
                        <Badge variant="success">{{ props.currentPlan.status }}</Badge>
                    </div>
                    <p class="mt-1 text-sm text-zinc-600">
                        {{ money(props.currentPlan.price_cents, props.currentPlan.currency) }} / {{ props.currentPlan.billing_cycle }}
                    </p>
                    <Form v-if="props.canManage" action="/billing/cancel" method="post" class="mt-4" v-slot="{ processing }">
                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Cancel subscription') }}</Button>
                    </Form>
                </template>
                <p v-else class="text-sm text-zinc-600">{{ t('No active plan. Choose a plan below.') }}</p>
            </div>

            <div class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <h2 class="mb-3 text-base font-semibold">{{ t('Usage') }}</h2>
                <div class="grid grid-cols-2 gap-3 text-sm">
                    <div>{{ t('Websites') }}: {{ props.usage.websites }}/{{ props.usage.max_websites }}</div>
                    <div>{{ t('Databases') }}: {{ props.usage.databases }}/{{ props.usage.max_databases }}</div>
                    <div>{{ t('Processes') }}: {{ props.usage.processes }}/{{ props.usage.max_processes }}</div>
                    <div>{{ t('Cron jobs') }}: {{ props.usage.cron_jobs }}/{{ props.usage.max_cron_jobs }}</div>
                </div>
            </div>
        </section>

        <section class="mb-8">
            <h2 class="mb-3 text-base font-semibold">{{ t('Plans') }}</h2>
            <div class="grid gap-4 md:grid-cols-3">
                <article v-for="plan in props.plans" :key="plan.id" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                    <h3 class="text-lg font-semibold">{{ plan.name }}</h3>
                    <p class="mt-1 text-sm text-zinc-600">{{ plan.description || t('Hosting plan') }}</p>
                    <p class="mt-3 text-xl font-semibold">{{ money(plan.price_cents, plan.currency) }}<span class="text-sm font-normal text-zinc-500"> / {{ plan.billing_cycle }}</span></p>
                    <ul class="mt-3 space-y-1 text-xs text-zinc-600">
                        <li v-for="[resource, value] in plan.limits" :key="resource">{{ resource }}: {{ value }}</li>
                    </ul>
                    <Form
                        v-if="props.canManage"
                        action="/billing/subscribe"
                        method="post"
                        class="mt-4"
                        v-slot="{ processing }"
                    >
                        <input type="hidden" name="plan_id" :value="plan.id" />
                        <Button type="submit" :disabled="processing || props.currentPlan?.plan_id === plan.id">
                            {{ props.currentPlan?.plan_id === plan.id ? t('Current plan') : t('Choose plan') }}
                        </Button>
                    </Form>
                </article>
            </div>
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
                            <th class="px-6 py-3 text-start">{{ t('Amount') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Issued') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="invoice in props.invoices" :key="invoice.id">
                            <td class="px-6 py-4 font-mono text-xs">{{ invoice.number }}</td>
                            <td class="px-6 py-4">{{ money(invoice.amount_cents, invoice.currency) }}</td>
                            <td class="px-6 py-4"><Badge :variant="invoice.status === 'paid' ? 'success' : 'warning'">{{ invoice.status }}</Badge></td>
                            <td class="px-6 py-4 text-xs text-zinc-500">{{ invoice.issued_at }}</td>
                        </tr>
                        <tr v-if="props.invoices.length === 0">
                            <td colspan="4" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No invoices yet.') }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
