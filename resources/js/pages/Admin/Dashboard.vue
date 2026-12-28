<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

const props = defineProps<{
    metrics: {
        users: number;
        roles: number;
    };
    permissions: string[];
}>();

const t = useTranslator();

const cards = computed(() => [
    { label: t('Users'), value: props.metrics.users, href: '/admin/users' },
    { label: t('Roles'), value: props.metrics.roles, href: '/admin' },
]);
</script>

<template>
    <PanelLayout :title="t('Administration')">
        <header class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Administration') }}</h1>
            <p class="mt-2 max-w-2xl text-sm text-zinc-600">
                {{ t('Monitor the platform and manage access for your team.') }}
            </p>
        </header>

        <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <Link
                v-for="card in cards"
                :key="card.label"
                :href="card.href"
                class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs transition-colors hover:border-zinc-300 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
            >
                <h2 class="text-sm font-medium text-zinc-600">{{ card.label }}</h2>
                <p class="mt-2 text-3xl font-semibold tracking-tight tabular-nums">{{ card.value }}</p>
            </Link>
            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs sm:col-span-2 lg:col-span-1">
                <h2 class="text-sm font-medium text-zinc-600">{{ t('Your permissions') }}</h2>
                <p class="mt-2 text-3xl font-semibold tracking-tight tabular-nums">{{ permissions.length }}</p>
                <p class="mt-1 text-sm text-zinc-500">{{ t('Granted through your roles.') }}</p>
            </section>
        </div>
    </PanelLayout>
</template>
