<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

const props = defineProps<{
    metrics: {
        users: number;
        roles: number;
        websites: number;
        databases: number;
        nodes: number;
        online_nodes: number;
        audit_logs: number;
    };
    permissions: string[];
}>();

const t = useTranslator();

const iconPaths: Record<string, string[]> = {
    users: [
        'M16 19v-1.5a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4V19',
        'M9.5 9.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
        'M21 19v-1.5a4 4 0 0 0-3-3.8',
        'M15.5 3.7a3 3 0 0 1 0 5.8',
    ],
    roles: ['M12 3l8 3v6c0 5-3.2 8.2-8 9-4.8-.8-8-4-8-9V6l8-3Z', 'M9 12l2 2 4-4'],
    websites: [
        'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z',
        'M3.6 9h16.8',
        'M3.6 15h16.8',
        'M12 3c2.5 2.7 3.5 5.7 3.5 9s-1 6.3-3.5 9c-2.5-2.7-3.5-5.7-3.5-9s1-6.3 3.5-9Z',
    ],
    databases: [
        'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Z',
        'M4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6',
        'M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6',
    ],
    nodes: [
        'M4 5h16a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z',
        'M4 13h16a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-4a1 1 0 0 1 1-1Z',
        'M7 8h.01',
        'M7 16h.01',
    ],
    audit: ['M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z', 'M14 3v5h5', 'M9 13h6', 'M9 17h4'],
    translations: ['M4 5h10', 'M9 3v2c0 4-2.5 7-6 8', 'M5 10c1.7 2.5 4.3 4.2 7 5', 'M13 21l4-9 4 9', 'M14.5 18h5'],
};

const cards = computed(() => [
    {
        label: t('Users'),
        value: props.metrics.users,
        href: props.permissions.includes('users.view') ? '/admin/users' : null,
        hint: t('Registered accounts'),
        icon: 'users',
        tone: 'bg-indigo-50 text-indigo-600',
    },
    {
        label: t('Roles'),
        value: props.metrics.roles,
        href: props.permissions.includes('roles.view') ? '/admin/roles' : null,
        hint: t('Access profiles'),
        icon: 'roles',
        tone: 'bg-violet-50 text-violet-600',
    },
    {
        label: t('Websites'),
        value: props.metrics.websites,
        href: props.permissions.includes('websites.view') ? '/websites' : null,
        hint: t('Hosted sites'),
        icon: 'websites',
        tone: 'bg-emerald-50 text-emerald-600',
    },
    {
        label: t('Databases'),
        value: props.metrics.databases,
        href: props.permissions.includes('databases.manage') ? '/databases' : null,
        hint: t('Managed databases'),
        icon: 'databases',
        tone: 'bg-amber-50 text-amber-600',
    },
]);

const shortcuts = computed(() =>
    [
        {
            href: '/admin/users',
            permission: 'users.view',
            label: t('Users'),
            description: t('View accounts and assigned roles.'),
            icon: 'users',
        },
        {
            href: '/admin/nodes',
            permission: 'nodes.view',
            label: t('Nodes'),
            description: t('Check server health and rotate agent tokens.'),
            icon: 'nodes',
        },
        {
            href: '/admin/audit-logs',
            permission: 'audit.view',
            label: t('Audit log'),
            description: t('Review sign-ins, security changes and admin actions.'),
            icon: 'audit',
        },
        {
            href: '/admin/translations',
            permission: 'translations.manage',
            label: t('Translations'),
            description: t('Adjust interface strings for each language.'),
            icon: 'translations',
        },
    ].filter((shortcut) => props.permissions.includes(shortcut.permission)),
);

const nodeHealth = computed(() => {
    if (props.metrics.nodes === 0) return 0;

    return Math.round((props.metrics.online_nodes / props.metrics.nodes) * 100);
});
</script>

<template>
    <PanelLayout :title="t('Administration')">
        <header class="mb-8 flex flex-wrap items-end justify-between gap-4">
            <div>
                <p class="text-[11px] font-semibold tracking-[0.14em] text-indigo-600 uppercase">
                    {{ t('Administration') }}
                </p>
                <h1 class="mt-1 text-2xl font-semibold tracking-tight">{{ t('Control center') }}</h1>
                <p class="mt-2 max-w-2xl text-sm text-zinc-600">
                    {{ t('Monitor the platform and manage access for your team.') }}
                </p>
            </div>
            <div class="flex flex-wrap gap-2">
                <Link
                    v-if="permissions.includes('users.view')"
                    href="/admin/users"
                    class="inline-flex h-10 items-center justify-center rounded-lg bg-indigo-600 px-4 text-sm font-medium text-white shadow-xs transition-colors hover:bg-indigo-500 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                >
                    {{ t('Manage users') }}
                </Link>
                <Link
                    v-if="permissions.includes('nodes.view')"
                    href="/admin/nodes"
                    class="inline-flex h-10 items-center justify-center rounded-lg bg-white px-4 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                >
                    {{ t('View nodes') }}
                </Link>
            </div>
        </header>

        <section class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <component
                :is="card.href ? Link : 'div'"
                v-for="card in cards"
                :key="card.label"
                :href="card.href ?? undefined"
                class="group rounded-xl border border-zinc-200 bg-white p-5 shadow-xs transition-all"
                :class="card.href ? 'hover:-translate-y-0.5 hover:border-zinc-300 hover:shadow-sm' : ''"
            >
                <div class="flex items-start justify-between gap-3">
                    <div>
                        <h2 class="text-sm font-medium text-zinc-600">{{ card.label }}</h2>
                        <p class="mt-2 text-3xl font-semibold tracking-tight text-zinc-900 tabular-nums">
                            {{ card.value }}
                        </p>
                    </div>
                    <span :class="['flex size-10 shrink-0 items-center justify-center rounded-xl', card.tone]">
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
                            <path v-for="path in iconPaths[card.icon]" :key="path" :d="path" />
                        </svg>
                    </span>
                </div>
                <p
                    class="mt-4 flex items-center justify-between gap-2 border-t border-zinc-100 pt-3 text-xs text-zinc-500"
                >
                    <span>{{ card.hint }}</span>
                    <svg
                        v-if="card.href"
                        aria-hidden="true"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.75"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class="size-4 shrink-0 text-zinc-400 transition-transform group-hover:translate-x-0.5 rtl:rotate-180 rtl:group-hover:-translate-x-0.5"
                    >
                        <path d="M5 12h14" />
                        <path d="M13 6l6 6-6 6" />
                    </svg>
                </p>
            </component>
        </section>

        <div class="mt-6 grid gap-6 lg:grid-cols-5">
            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs lg:col-span-2">
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-base font-semibold">{{ t('Platform status') }}</h2>
                    <span
                        class="inline-flex items-center gap-1.5 rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-600 ring-1 ring-zinc-200 ring-inset"
                    >
                        <span
                            aria-hidden="true"
                            :class="[
                                'size-1.5 rounded-full',
                                metrics.online_nodes > 0 ? 'bg-emerald-500' : 'bg-zinc-400',
                            ]"
                        />
                        {{ metrics.online_nodes }} / {{ metrics.nodes }} {{ t('online') }}
                    </span>
                </div>

                <div class="mt-5">
                    <div class="h-1.5 overflow-hidden rounded-full bg-zinc-100">
                        <div
                            class="h-full rounded-full bg-emerald-500 transition-all"
                            :style="{ width: `${nodeHealth}%` }"
                        />
                    </div>
                </div>

                <dl class="mt-5 divide-y divide-zinc-100 text-sm">
                    <div class="flex items-center justify-between gap-3 py-3">
                        <dt class="text-zinc-600">{{ t('Server nodes') }}</dt>
                        <dd class="font-semibold text-zinc-900 tabular-nums">{{ metrics.nodes }}</dd>
                    </div>
                    <div class="flex items-center justify-between gap-3 py-3">
                        <dt class="text-zinc-600">{{ t('Online nodes') }}</dt>
                        <dd class="font-semibold text-zinc-900 tabular-nums">{{ metrics.online_nodes }}</dd>
                    </div>
                    <div class="flex items-center justify-between gap-3 py-3">
                        <dt class="text-zinc-600">{{ t('Audit events') }}</dt>
                        <dd class="font-semibold text-zinc-900 tabular-nums">{{ metrics.audit_logs }}</dd>
                    </div>
                    <div class="flex items-center justify-between gap-3 pt-3">
                        <dt class="text-zinc-600">{{ t('Your permissions') }}</dt>
                        <dd class="font-semibold text-zinc-900 tabular-nums">{{ permissions.length }}</dd>
                    </div>
                </dl>
            </section>

            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs lg:col-span-3">
                <h2 class="text-base font-semibold">{{ t('Quick access') }}</h2>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Jump to a management area.') }}</p>

                <div v-if="shortcuts.length > 0" class="mt-5 grid gap-3 sm:grid-cols-2">
                    <Link
                        v-for="shortcut in shortcuts"
                        :key="shortcut.href"
                        :href="shortcut.href"
                        class="group flex items-start gap-3 rounded-xl border border-zinc-200 p-3.5 transition-colors hover:border-indigo-200 hover:bg-indigo-50/40 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                    >
                        <span
                            class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-zinc-100 text-zinc-600 transition-colors group-hover:bg-white group-hover:text-indigo-600"
                        >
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
                                <path v-for="path in iconPaths[shortcut.icon]" :key="path" :d="path" />
                            </svg>
                        </span>
                        <span class="min-w-0">
                            <span class="block text-sm font-semibold text-zinc-900">{{ shortcut.label }}</span>
                            <span class="mt-0.5 block text-xs leading-relaxed text-zinc-600">
                                {{ shortcut.description }}
                            </span>
                        </span>
                    </Link>
                </div>
                <p v-else class="mt-5 rounded-xl bg-zinc-50 px-4 py-6 text-center text-sm text-zinc-500">
                    {{ t('No additional management areas are available for your roles.') }}
                </p>
            </section>
        </div>
    </PanelLayout>
</template>
