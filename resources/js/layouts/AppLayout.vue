<script setup lang="ts">
import { Form, Head, Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import LanguageSwitcher from '../components/LanguageSwitcher.vue';
import Button from '../components/ui/Button.vue';
import { cn } from '../lib/cn';
import { useDocumentDirection, useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

defineProps<{
    title: string;
}>();

const t = useTranslator();
useDocumentDirection();

const page = usePage<SharedProps>();
const auth = computed(() => page.props.auth);
const status = computed(() => page.props.status);
const user = computed(() => auth.value.user);
const isAdmin = computed(() => auth.value.permissions.includes('admin.access'));
const canManageTranslations = computed(() => auth.value.permissions.includes('translations.manage'));

const pathname = typeof window !== 'undefined' ? window.location.pathname : '';
const isAdminPage = pathname.startsWith('/admin');
const isTranslationsPage = pathname.startsWith('/admin/translations');

const navItems = computed(() => [
    { href: '/dashboard', label: t('Dashboard'), active: !isAdminPage },
    ...(isAdmin.value
        ? [{ href: '/admin', label: t('Administration'), active: isAdminPage && !isTranslationsPage }]
        : []),
    ...(canManageTranslations.value
        ? [{ href: '/admin/translations', label: t('Translations'), active: isTranslationsPage }]
        : []),
]);
</script>

<template>
    <Head :title="title" />
    <div class="min-h-screen bg-zinc-50 text-zinc-900">
        <header class="border-b border-zinc-200 bg-white">
            <div class="mx-auto flex h-16 max-w-6xl items-center justify-between gap-6 px-6">
                <div class="flex items-center gap-8">
                    <Link href="/dashboard" class="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                        <span
                            aria-hidden="true"
                            class="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                        >
                            V
                        </span>
                        {{ t('VeeHost') }}
                    </Link>
                    <nav :aria-label="t('Main navigation')" class="hidden items-center gap-1 sm:flex">
                        <Link
                            v-for="item in navItems"
                            :key="item.href"
                            :href="item.href"
                            :aria-current="item.active ? 'page' : undefined"
                            :class="
                                cn(
                                    'rounded-lg px-3 py-2 text-sm font-medium transition-colors',
                                    item.active
                                        ? 'bg-zinc-100 text-zinc-900'
                                        : 'text-zinc-600 hover:bg-zinc-50 hover:text-zinc-900',
                                )
                            "
                        >
                            {{ item.label }}
                        </Link>
                    </nav>
                </div>
                <div class="flex items-center gap-3">
                    <LanguageSwitcher class="hidden sm:block" />
                    <span v-if="user" class="hidden text-sm text-zinc-600 md:inline">{{ user.email }}</span>
                    <Form action="/logout" method="post" v-slot="{ processing }">
                        <Button type="submit" variant="secondary" :disabled="processing">
                            {{ t('Sign out') }}
                        </Button>
                    </Form>
                </div>
            </div>
        </header>

        <main class="mx-auto max-w-6xl px-6 py-10">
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
</template>
