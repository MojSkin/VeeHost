<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';

import AppLayout from '../layouts/AppLayout.vue';
import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

const t = useTranslator();
const page = usePage<SharedProps>();
const user = computed(() => page.props.auth.user);
</script>

<template>
    <AppLayout :title="t('Dashboard')">
        <section class="rounded-xl border border-zinc-200 bg-white p-8 shadow-xs">
            <h1 class="text-2xl font-semibold tracking-tight">
                {{ user ? t('Welcome, :name', { name: user.name }) : t('Welcome') }}
            </h1>
            <p class="mt-2 max-w-2xl text-sm leading-relaxed text-zinc-600">
                {{
                    t(
                        'Your account is ready. Websites, domains, databases and deployments will appear here as the control plane grows.',
                    )
                }}
            </p>
        </section>
    </AppLayout>
</template>
