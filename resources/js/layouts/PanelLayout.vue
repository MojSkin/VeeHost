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
const permissions = computed(() => auth.value.permissions);
const user = computed(() => auth.value.user);

const pathname = typeof window !== 'undefined' ? window.location.pathname : '';
const isActive = (href: string) => pathname === href || pathname.startsWith(`${href}/`);

const groups = computed<NavGroup[]>(() => [
    {
        label: null,
        items: [
            { href: '/dashboard', label: t('Dashboard'), active: isActive('/dashboard') },
            ...(permissions.value.includes('websites.view')
                ? [{ href: '/websites', label: t('Websites'), active: isActive('/websites') }]
                : []),
            ...(permissions.value.includes('databases.manage')
                ? [{ href: '/databases', label: t('Databases'), active: isActive('/databases') }]
                : []),
        ],
    },
    ...(permissions.value.includes('admin.access')
        ? [
              {
                  label: t('Administration'),
                  items: [
                      { href: '/admin', label: t('Overview'), active: pathname === '/admin' },
                      ...(permissions.value.includes('users.view')
                          ? [{ href: '/admin/users', label: t('Users'), active: isActive('/admin/users') }]
                          : []),
                      ...(permissions.value.includes('audit.view')
                          ? [
                                {
                                    href: '/admin/audit-logs',
                                    label: t('Audit log'),
                                    active: isActive('/admin/audit-logs'),
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('nodes.view')
                          ? [
                                {
                                    href: '/admin/nodes',
                                    label: t('Nodes'),
                                    active: isActive('/admin/nodes'),
                                },
                            ]
                          : []),
                      ...(permissions.value.includes('translations.manage')
                          ? [
                                {
                                    href: '/admin/translations',
                                    label: t('Translations'),
                                    active: isActive('/admin/translations'),
                                },
                            ]
                          : []),
                  ],
              },
          ]
        : []),
    {
        label: t('Account'),
        items: [{ href: '/settings/security', label: t('Security'), active: isActive('/settings/security') }],
    },
]);

const linkClass = (active: boolean) =>
    cn(
        'flex items-center rounded-lg px-3 py-2 text-sm font-medium transition-colors',
        'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600',
        active ? 'bg-zinc-900 text-white' : 'text-zinc-700 hover:bg-zinc-100 hover:text-zinc-900',
    );
</script>

<template>
    <Head :title="title" />
    <div class="min-h-screen bg-zinc-50 text-zinc-900 lg:flex">
        <aside class="hidden w-64 shrink-0 border-e border-zinc-200 bg-white lg:flex lg:flex-col">
            <div class="flex h-16 items-center border-b border-zinc-200 px-5">
                <Link href="/dashboard" class="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                    <span
                        aria-hidden="true"
                        class="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                    >
                        V
                    </span>
                    {{ t('VeeHost') }}
                </Link>
            </div>
            <nav :aria-label="t('Main navigation')" class="flex-1 space-y-6 px-3 py-5">
                <div v-for="(group, index) in groups" :key="group.label ?? `group-${index}`">
                    <p v-if="group.label" class="px-3 pb-2 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        {{ group.label }}
                    </p>
                    <ul class="space-y-1">
                        <li v-for="item in group.items" :key="item.href">
                            <Link
                                :href="item.href"
                                :aria-current="item.active ? 'page' : undefined"
                                :class="linkClass(item.active)"
                            >
                                {{ item.label }}
                            </Link>
                        </li>
                    </ul>
                </div>
            </nav>
            <div class="border-t border-zinc-200 px-5 py-4">
                <template v-if="user">
                    <p class="truncate text-sm font-medium text-zinc-900">{{ user.name }}</p>
                    <p class="truncate text-xs text-zinc-500">{{ user.email }}</p>
                </template>
            </div>
        </aside>

        <div class="flex min-w-0 flex-1 flex-col">
            <header
                class="sticky top-0 z-10 flex h-16 items-center justify-between gap-4 border-b border-zinc-200 bg-white px-4 sm:px-6"
            >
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
                <p class="hidden text-sm font-medium text-zinc-600 lg:block">{{ title }}</p>
                <div class="flex items-center gap-3">
                    <LanguageSwitcher class="hidden sm:block" />
                    <Form action="/logout" method="post" v-slot="{ processing }">
                        <Button type="submit" variant="secondary" :disabled="processing">
                            {{ t('Sign out') }}
                        </Button>
                    </Form>
                </div>
            </header>

            <main class="mx-auto w-full max-w-6xl flex-1 px-4 py-8 sm:px-6 lg:py-10">
                <div
                    v-if="status"
                    role="status"
                    class="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
                >
                    {{ status }}
                </div>
                <slot />
            </main>
        </div>
    </div>
</template>
