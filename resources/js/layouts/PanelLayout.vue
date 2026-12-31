<script setup lang="ts">
import { Form, Head, Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import LanguageSwitcher from '../components/LanguageSwitcher.vue';
import Button from '../components/ui/Button.vue';
import { cn } from '../lib/cn';
import { useDocumentDirection, useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

type NavItem = {
    href: string;
    label: string;
    active: boolean;
    icon: string;
};

type NavGroup = {
    label: string | null;
    items: NavItem[];
};

defineProps<{
    title: string;
}>();

const t = useTranslator();
useDocumentDirection();

const page = usePage<SharedProps>();
const auth = computed(() => page.props.auth);
const status = computed(() => page.props.status);
const unreadNotifications = computed(() => page.props.unreadNotifications ?? 0);
const permissions = computed(() => auth.value.permissions);
const user = computed(() => auth.value.user);
const initials = computed(() =>
    (user.value?.name ?? '')
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase() ?? '')
        .join(''),
);

const pathname = typeof window !== 'undefined' ? window.location.pathname : '';
const isActive = (href: string) => pathname === href || pathname.startsWith(`${href}/`);

const iconPaths: Record<string, string[]> = {
    dashboard: ['M4 4h6v6H4z', 'M14 4h6v6h-6z', 'M4 14h6v6H4z', 'M14 14h6v6h-6z'],
    notifications: ['M18 8a6 6 0 1 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9Z', 'M10 21h4'],
    email: ['M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z', 'M3 7l9 6 9-6'],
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
    overview: ['M12 3l8 3v6c0 5-3.2 8.2-8 9-4.8-.8-8-4-8-9V6l8-3Z', 'M9 12l2 2 4-4'],
    users: [
        'M16 19v-1.5a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4V19',
        'M9.5 9.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
        'M21 19v-1.5a4 4 0 0 0-3-3.8',
        'M15.5 3.7a3 3 0 0 1 0 5.8',
    ],
    nodes: [
        'M4 5h16a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z',
        'M4 13h16a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-4a1 1 0 0 1 1-1Z',
        'M7 8h.01',
        'M7 16h.01',
    ],
    audit: ['M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z', 'M14 3v5h5', 'M9 13h6', 'M9 17h4'],
    roles: ['M12 3l8 3v6c0 5-3.2 8.2-8 9-4.8-.8-8-4-8-9V6l8-3Z', 'M9 12l2 2 4-4'],
    translations: ['M4 5h10', 'M9 3v2c0 4-2.5 7-6 8', 'M5 10c1.7 2.5 4.3 4.2 7 5', 'M13 21l4-9 4 9', 'M14.5 18h5'],
    security: ['M12 3l8 3v6c0 5-3.2 8.2-8 9-4.8-.8-8-4-8-9V6l8-3Z', 'M12 11v4', 'M12 8h.01'],
    billing: ['M3 6h18v12H3z', 'M3 10h18', 'M7 15h3'],
    dns: ['M4 6h16', 'M4 12h16', 'M4 18h16', 'M7 4v4', 'M17 10v4', 'M7 16v4'],
};

const groups = computed<NavGroup[]>(() => [
    {
        label: t('Workspace'),
        items: [
            { href: '/dashboard', label: t('Dashboard'), active: isActive('/dashboard'), icon: 'dashboard' },
            {
                href: '/notifications',
                label: unreadNotifications.value > 0 ? `${t('Notifications')} (${unreadNotifications.value})` : t('Notifications'),
                active: isActive('/notifications'),
                icon: 'notifications',
            },
            ...(permissions.value.includes('websites.view')
                ? [{ href: '/websites', label: t('Websites'), active: isActive('/websites'), icon: 'websites' }]
                : []),
            ...(permissions.value.includes('databases.manage')
                ? [{ href: '/databases', label: t('Databases'), active: isActive('/databases'), icon: 'databases' }]
                : []),
            ...(permissions.value.includes('billing.view')
                ? [{ href: '/billing', label: t('Billing'), active: isActive('/billing'), icon: 'billing' }]
                : []),
            ...(permissions.value.includes('resellers.view')
                ? [{ href: '/reseller', label: t('Reseller'), active: isActive('/reseller'), icon: 'users' }]
                : []),
        ],
    },
    ...(permissions.value.includes('admin.access')
        ? [
              {
                  label: t('Administration'),
                  items: [
                      { href: '/admin', label: t('Overview'), active: pathname === '/admin', icon: 'overview' },
                      ...(permissions.value.includes('users.view')
                          ? [
                                {
                                    href: '/admin/users',
                                    label: t('Users'),
                                    active: isActive('/admin/users'),
                                    icon: 'users',
                                },
                                ...(permissions.value.includes('tenants.view')
                                    ? [
                                          {
                                              href: '/admin/tenants',
                                              label: t('Tenants'),
                                              active: isActive('/admin/tenants'),
                                              icon: 'users',
                                          },
                                      ]
                                    : []),
                            ]
                          : []),
                      ...(permissions.value.includes('roles.view')
                          ? [
                                {
                                    href: '/admin/roles',
                                    label: t('Roles'),
                                    active: isActive('/admin/roles'),
                                    icon: 'roles',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('nodes.view')
                          ? [
                                {
                                    href: '/admin/nodes',
                                    label: t('Nodes'),
                                    active: isActive('/admin/nodes'),
                                    icon: 'nodes',
                                },
                                {
                                    href: '/admin/node-jobs',
                                    label: t('Node jobs'),
                                    active: isActive('/admin/node-jobs'),
                                    icon: 'nodes',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('billing.view')
                          ? [
                                {
                                    href: '/admin/billing',
                                    label: t('Billing'),
                                    active: isActive('/admin/billing'),
                                    icon: 'billing',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('dns.view')
                          ? [
                                {
                                    href: '/admin/dns',
                                    label: t('DNS'),
                                    active: isActive('/admin/dns'),
                                    icon: 'dns',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('audit.view')
                          ? [
                                {
                                    href: '/admin/audit-logs',
                                    label: t('Audit log'),
                                    active: isActive('/admin/audit-logs'),
                                    icon: 'audit',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('settings.manage')
                          ? [
                                {
                                    href: '/admin/security',
                                    label: t('Security policy'),
                                    active: isActive('/admin/security'),
                                    icon: 'security',
                                },
                                {
                                    href: '/admin/email',
                                    label: t('Email'),
                                    active: isActive('/admin/email'),
                                    icon: 'email',
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('translations.manage')
                          ? [
                                {
                                    href: '/admin/translations',
                                    label: t('Translations'),
                                    active: isActive('/admin/translations'),
                                    icon: 'translations',
                                },
                            ]
                          : []),
                  ],
              },
          ]
        : []),
    {
        label: t('Account'),
        items: [
            {
                href: '/settings/security',
                label: t('Security'),
                active: isActive('/settings/security'),
                icon: 'security',
            },
            {
                href: '/settings/tokens',
                label: t('API tokens'),
                active: isActive('/settings/tokens'),
                icon: 'security',
            },
        ],
    },
]);

const mobileItems = computed(() => groups.value.flatMap((group) => group.items));

const linkClass = (active: boolean) =>
    cn(
        'group relative flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-colors',
        'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600',
        active
            ? 'bg-indigo-50 text-indigo-700 ring-1 ring-indigo-100 ring-inset'
            : 'text-zinc-600 hover:bg-zinc-100/80 hover:text-zinc-900',
    );
</script>

<template>
    <Head :title="title" />
    <div class="min-h-screen bg-zinc-50 text-zinc-900 lg:flex">
        <aside class="hidden w-72 shrink-0 border-e border-zinc-200/80 bg-white lg:flex lg:flex-col">
            <div class="flex h-16 items-center border-b border-zinc-200/80 px-5">
                <Link href="/dashboard" class="flex items-center gap-3">
                    <span
                        aria-hidden="true"
                        class="flex size-9 items-center justify-center rounded-xl bg-indigo-600 text-sm font-bold text-white shadow-sm shadow-indigo-600/25"
                    >
                        V
                    </span>
                    <span class="flex flex-col">
                        <span class="text-base leading-none font-semibold tracking-tight">{{ t('VeeHost') }}</span>
                        <span class="mt-1.5 text-[10px] font-semibold tracking-[0.14em] text-zinc-400 uppercase">
                            {{ t('Control plane') }}
                        </span>
                    </span>
                </Link>
            </div>

            <nav :aria-label="t('Main navigation')" class="flex-1 space-y-7 overflow-y-auto px-3 py-6">
                <div v-for="(group, index) in groups" :key="group.label ?? `group-${index}`">
                    <p
                        v-if="group.label"
                        class="px-3 pb-2 text-[11px] font-semibold tracking-[0.12em] text-zinc-400 uppercase"
                    >
                        {{ group.label }}
                    </p>
                    <ul class="space-y-1">
                        <li v-for="item in group.items" :key="item.href">
                            <Link
                                :href="item.href"
                                :aria-current="item.active ? 'page' : undefined"
                                :class="linkClass(item.active)"
                            >
                                <span
                                    v-if="item.active"
                                    aria-hidden="true"
                                    class="absolute inset-y-2 start-0 w-1 rounded-full bg-indigo-600"
                                />
                                <svg
                                    aria-hidden="true"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="1.75"
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    :class="
                                        cn(
                                            'size-5 shrink-0',
                                            item.active ? 'text-indigo-600' : 'text-zinc-400 group-hover:text-zinc-600',
                                        )
                                    "
                                >
                                    <path v-for="path in iconPaths[item.icon]" :key="path" :d="path" />
                                </svg>
                                <span class="truncate">{{ item.label }}</span>
                            </Link>
                        </li>
                    </ul>
                </div>
            </nav>

            <div class="border-t border-zinc-200/80 p-3">
                <div
                    v-if="user"
                    class="flex items-center gap-3 rounded-xl bg-zinc-50 p-3 ring-1 ring-zinc-200/70 ring-inset"
                >
                    <span
                        aria-hidden="true"
                        class="flex size-9 shrink-0 items-center justify-center rounded-full bg-zinc-900 text-xs font-semibold text-white"
                    >
                        {{ initials || 'U' }}
                    </span>
                    <div class="min-w-0 flex-1">
                        <p class="truncate text-sm font-semibold text-zinc-900">{{ user.name }}</p>
                        <p class="truncate text-xs text-zinc-500">{{ user.email }}</p>
                    </div>
                </div>
            </div>
        </aside>

        <div class="flex min-w-0 flex-1 flex-col">
            <header
                class="sticky top-0 z-10 flex h-16 items-center justify-between gap-4 border-b border-zinc-200/80 bg-white/90 px-4 backdrop-blur sm:px-6 lg:px-8"
            >
                <div class="flex min-w-0 items-center gap-3">
                    <Link
                        href="/dashboard"
                        class="flex items-center gap-2.5 text-base font-semibold tracking-tight lg:hidden"
                    >
                        <span
                            aria-hidden="true"
                            class="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                        >
                            V
                        </span>
                        {{ t('VeeHost') }}
                    </Link>
                    <div class="hidden min-w-0 lg:block">
                        <p class="text-[10px] font-semibold tracking-[0.14em] text-zinc-400 uppercase">
                            {{ t('Workspace') }}
                        </p>
                        <p class="truncate text-sm font-semibold text-zinc-900">{{ title }}</p>
                    </div>
                </div>
                <div class="flex items-center gap-3">
                    <LanguageSwitcher class="hidden sm:block" />
                    <Form action="/logout" method="post" v-slot="{ processing }">
                        <Button type="submit" variant="secondary" :disabled="processing">
                            {{ t('Sign out') }}
                        </Button>
                    </Form>
                </div>
            </header>

            <nav
                :aria-label="t('Main navigation')"
                class="flex gap-1 overflow-x-auto border-b border-zinc-200/80 bg-white px-4 py-2 lg:hidden"
            >
                <Link
                    v-for="item in mobileItems"
                    :key="item.href"
                    :href="item.href"
                    :aria-current="item.active ? 'page' : undefined"
                    :class="
                        cn(
                            'flex shrink-0 items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap transition-colors',
                            item.active
                                ? 'bg-indigo-50 text-indigo-700'
                                : 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900',
                        )
                    "
                >
                    <svg
                        aria-hidden="true"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.75"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class="size-4 shrink-0"
                    >
                        <path v-for="path in iconPaths[item.icon]" :key="path" :d="path" />
                    </svg>
                    {{ item.label }}
                </Link>
            </nav>

            <main class="mx-auto w-full max-w-7xl flex-1 px-4 py-8 sm:px-6 lg:px-8 lg:py-10">
                <div
                    v-if="status"
                    role="status"
                    class="mb-6 rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
                >
                    {{ status }}
                </div>
                <slot />
            </main>
        </div>
    </div>
</template>
