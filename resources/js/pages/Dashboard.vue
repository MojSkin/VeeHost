<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import PanelLayout from '../layouts/PanelLayout.vue';
import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

const t = useTranslator();
const page = usePage<SharedProps>();
const user = computed(() => page.props.auth.user);
const permissions = computed(() => page.props.auth.permissions);

const shortcuts = computed(() =>
    [
        {
            href: '/websites',
            permission: 'websites.view',
            label: t('Websites'),
            description: t('Manage sites, domains and SSL certificates.'),
            icon: [
                'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z',
                'M3.6 9h16.8',
                'M3.6 15h16.8',
                'M12 3c2.5 2.7 3.5 5.7 3.5 9s-1 6.3-3.5 9c-2.5-2.7-3.5-5.7-3.5-9s1-6.3 3.5-9Z',
            ],
        },
        {
            href: '/databases',
            permission: 'databases.manage',
            label: t('Databases'),
            description: t('Create databases, users and access grants.'),
            icon: [
                'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Z',
                'M4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6',
                'M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6',
            ],
        },
        {
            href: '/settings/security',
            permission: null,
            label: t('Security'),
            description: t('Protect your account with two-factor authentication.'),
            icon: ['M12 3l8 3v6c0 5-3.2 8.2-8 9-4.8-.8-8-4-8-9V6l8-3Z', 'M12 11v4', 'M12 8h.01'],
        },
    ].filter((shortcut) => shortcut.permission === null || permissions.value.includes(shortcut.permission)),
);
</script>

<template>
    <PanelLayout :title="t('Dashboard')">
        <section class="overflow-hidden rounded-2xl border border-zinc-200 bg-white p-8 shadow-xs sm:p-10">
            <div class="max-w-2xl">
                <p class="text-[11px] font-semibold tracking-[0.14em] text-indigo-600 uppercase">
                    {{ t('Workspace') }}
                </p>
                <h1 class="mt-2 text-3xl font-semibold tracking-tight text-zinc-900">
                    {{ user ? t('Welcome, :name', { name: user.name }) : t('Welcome') }}
                </h1>
                <p class="mt-3 text-sm leading-relaxed text-zinc-600">
                    {{
                        t(
                            'Your account is ready. Websites, domains, databases and deployments will appear here as the control plane grows.',
                        )
                    }}
                </p>
                <div class="mt-6 flex flex-wrap gap-3">
                    <Link
                        v-if="permissions.includes('websites.view')"
                        href="/websites"
                        class="inline-flex h-10 items-center justify-center rounded-lg bg-indigo-600 px-4 text-sm font-medium text-white shadow-xs transition-colors hover:bg-indigo-500 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                    >
                        {{ t('Open websites') }}
                    </Link>
                    <Link
                        v-if="permissions.includes('databases.manage')"
                        href="/databases"
                        class="inline-flex h-10 items-center justify-center rounded-lg bg-white px-4 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                    >
                        {{ t('Manage databases') }}
                    </Link>
                </div>
            </div>
        </section>

        <section class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <Link
                v-for="shortcut in shortcuts"
                :key="shortcut.href"
                :href="shortcut.href"
                class="group flex items-start gap-4 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs transition-all hover:-translate-y-0.5 hover:border-zinc-300 hover:shadow-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
            >
                <span class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600">
                    <svg
                        aria-hidden="true"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.75"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class="size-5"
                    >
                        <path v-for="path in shortcut.icon" :key="path" :d="path" />
                    </svg>
                </span>
                <span class="min-w-0">
                    <span class="block text-sm font-semibold text-zinc-900">{{ shortcut.label }}</span>
                    <span class="mt-1 block text-xs leading-relaxed text-zinc-600">{{ shortcut.description }}</span>
                </span>
            </Link>
        </section>
    </PanelLayout>
</template>
