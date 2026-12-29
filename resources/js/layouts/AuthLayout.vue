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
    <div class="auth-shell min-h-screen bg-[#101b20] text-[#eff6f2]">
        <div class="absolute end-6 top-6 z-20">
            <LanguageSwitcher />
        </div>
        <div class="grid min-h-screen lg:grid-cols-2">
            <aside
                class="relative hidden flex-col justify-between overflow-hidden border-e border-[#2c4549] bg-[#192b31] p-12 lg:flex"
            >
                <div
                    aria-hidden="true"
                    class="pointer-events-none absolute inset-0 bg-[radial-gradient(60%_50%_at_20%_0%,rgba(94,214,192,0.18),transparent),radial-gradient(40%_40%_at_100%_100%,rgba(142,185,232,0.12),transparent)]"
                />
                <Link href="/" class="relative flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                    <span
                        aria-hidden="true"
                        class="flex size-8 items-center justify-center rounded-lg bg-[#5ed6c0] text-sm font-bold text-[#102522]"
                    >
                        V
                    </span>
                    {{ t('VeeHost') }}
                </Link>
                <div class="relative max-w-md space-y-4">
                    <p class="text-3xl leading-tight font-semibold tracking-tight">
                        {{ t('One control plane for every site you host.') }}
                    </p>
                    <p class="text-base leading-relaxed text-[#9eb1ad]">
                        {{
                            t(
                                'Manage websites, domains, databases, certificates and deployments from a single secure panel.',
                            )
                        }}
                    </p>
                </div>
                <p class="relative text-sm text-[#9eb1ad]">{{ t('Managed hosting for modern applications.') }}</p>
            </aside>

            <main class="flex w-full flex-1 items-center justify-center px-6 py-12">
                <div class="w-full max-w-sm">
                    <Link
                        href="/"
                        class="mb-10 inline-flex items-center gap-2.5 text-lg font-semibold tracking-tight lg:hidden"
                    >
                        <span
                            aria-hidden="true"
                            class="flex size-8 items-center justify-center rounded-lg bg-[#5ed6c0] text-sm font-bold text-[#102522]"
                        >
                            V
                        </span>
                        {{ t('VeeHost') }}
                    </Link>
                    <header class="mb-8 space-y-1.5">
                        <h1 class="text-2xl font-semibold tracking-tight">{{ title }}</h1>
                        <p v-if="description" class="text-sm text-[#9eb1ad]">{{ description }}</p>
                    </header>
                    <slot />
                </div>
            </main>
        </div>
    </div>
</template>

<style>
.auth-shell {
    font-family: Shabnam, Tahoma, sans-serif;
}
</style>
