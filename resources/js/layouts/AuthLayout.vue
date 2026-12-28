<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import LanguageSwitcher from '../components/LanguageSwitcher.vue';
import { useDocumentDirection, useTranslator } from '../lib/i18n';

defineProps<{
    title: string;
    description?: string;
}>();

const t = useTranslator();
useDocumentDirection();
</script>

<template>
    <Head :title="title" />
    <div class="relative flex min-h-screen bg-zinc-50 text-zinc-900">
        <div class="absolute end-6 top-6 z-20">
            <LanguageSwitcher />
        </div>
        <aside
            class="relative hidden w-1/2 flex-col justify-between overflow-hidden bg-zinc-950 p-12 text-white lg:flex"
        >
            <div
                aria-hidden="true"
                class="pointer-events-none absolute inset-0 bg-[radial-gradient(60%_50%_at_20%_0%,rgba(99,102,241,0.35),transparent),radial-gradient(40%_40%_at_100%_100%,rgba(16,185,129,0.2),transparent)]"
            />
            <Link href="/" class="relative flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                <span
                    aria-hidden="true"
                    class="flex size-8 items-center justify-center rounded-lg bg-indigo-500 text-sm font-bold"
                >
                    V
                </span>
                {{ t('VeeHost') }}
            </Link>
            <div class="relative max-w-md space-y-4">
                <p class="text-3xl leading-tight font-semibold tracking-tight">
                    {{ t('One control plane for every site you host.') }}
                </p>
                <p class="text-base leading-relaxed text-zinc-400">
                    {{
                        t(
                            'Manage websites, domains, databases, certificates and deployments from a single secure panel.',
                        )
                    }}
                </p>
            </div>
            <p class="relative text-sm text-zinc-500">{{ t('Managed hosting for modern applications.') }}</p>
        </aside>

        <main class="flex w-full flex-1 items-center justify-center px-6 py-12 lg:w-1/2">
            <div class="w-full max-w-sm">
                <Link
                    href="/"
                    class="mb-10 inline-flex items-center gap-2.5 text-lg font-semibold tracking-tight lg:hidden"
                >
                    <span
                        aria-hidden="true"
                        class="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                    >
                        V
                    </span>
                    {{ t('VeeHost') }}
                </Link>
                <header class="mb-8 space-y-1.5">
                    <h1 class="text-2xl font-semibold tracking-tight">{{ title }}</h1>
                    <p v-if="description" class="text-sm text-zinc-600">{{ description }}</p>
                </header>
                <slot />
            </div>
        </main>
    </div>
</template>
