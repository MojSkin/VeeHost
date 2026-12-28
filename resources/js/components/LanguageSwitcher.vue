<script setup lang="ts">
import { Form, usePage } from '@inertiajs/vue3';

import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

const t = useTranslator();
const { locale, locales } = usePage<SharedProps>().props;

function submit(event: Event) {
    const select = event.target as HTMLSelectElement;

    select.form?.requestSubmit();
}
</script>

<template>
    <Form action="/locale" method="post" v-slot="{ processing }">
        <select
            name="locale"
            :aria-label="t('Language')"
            :value="locale"
            :disabled="processing"
            class="h-9 rounded-lg border-0 bg-white py-0 ps-3 pe-8 text-sm text-zinc-700 shadow-xs ring-1 ring-zinc-300 ring-inset focus:ring-2 focus:ring-indigo-600 focus:ring-inset focus-visible:outline-none disabled:text-zinc-400"
            @change="submit"
        >
            <option v-for="option in locales" :key="option.code" :value="option.code">
                {{ option.name }}
            </option>
        </select>
    </Form>
</template>
