<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type LocaleOption = {
    code: string;
    name: string;
};

type Entry = {
    key: string;
    value: string;
    overridden: boolean;
};

const props = defineProps<{
    locales: LocaleOption[];
    locale: string;
    entries: Entry[];
}>();

const t = useTranslator();
const current = computed(() => props.locales.find((option) => option.code === props.locale));
</script>

<template>
    <PanelLayout :title="t('Translations')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Translations') }}</h1>
            <p class="mt-2 max-w-2xl text-sm text-zinc-600">
                {{
                    t(
                        'Change interface strings for each language without editing code. Overrides are stored in the database and replace the language file values.',
                    )
                }}
            </p>
        </header>

        <nav :aria-label="t('Languages')" class="mb-6 flex flex-wrap gap-2">
            <Link
                v-for="option in locales"
                :key="option.code"
                :href="`/admin/translations?locale=${option.code}`"
                :aria-current="option.code === locale ? 'page' : undefined"
                :class="
                    option.code === locale
                        ? 'rounded-lg bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white'
                        : 'rounded-lg bg-white px-3 py-1.5 text-sm font-medium text-zinc-700 ring-1 ring-zinc-200 ring-inset hover:bg-zinc-50'
                "
            >
                {{ option.name }}
            </Link>
        </nav>

        <p class="mb-4 text-sm text-zinc-600">
            {{ t('Editing :language (:code)', { language: current?.name ?? locale, code: locale }) }}
        </p>

        <div class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <ul class="divide-y divide-zinc-200">
                <li
                    v-for="entry in entries"
                    :key="entry.key"
                    class="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)_auto] md:items-center"
                >
                    <div class="min-w-0">
                        <p class="text-sm font-medium break-words text-zinc-900">{{ entry.key }}</p>
                        <span
                            v-if="entry.overridden"
                            class="mt-1 inline-block rounded-full bg-indigo-50 px-2 py-0.5 text-xs font-medium text-indigo-700 ring-1 ring-indigo-200 ring-inset"
                        >
                            {{ t('Overridden') }}
                        </span>
                    </div>
                    <Form action="/admin/translations" method="post" class="contents" v-slot="{ errors, processing }">
                        <input type="hidden" name="locale" :value="locale" />
                        <input type="hidden" name="key" :value="entry.key" />
                        <label class="min-w-0">
                            <span class="sr-only">{{ t('Translation for :key', { key: entry.key }) }}</span>
                            <input
                                name="value"
                                type="text"
                                :value="entry.value"
                                dir="auto"
                                :aria-invalid="errors.value ? true : undefined"
                                class="block w-full rounded-lg border-0 bg-white px-3 py-1.5 text-sm text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset focus:ring-2 focus:ring-indigo-600 focus:ring-inset focus-visible:outline-none"
                            />
                            <p v-if="errors.value" class="mt-1 text-sm text-red-600">{{ errors.value }}</p>
                        </label>
                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save') }}</Button>
                    </Form>
                    <Form
                        v-if="entry.overridden"
                        action="/admin/translations/remove"
                        method="post"
                        class="md:col-start-3"
                        v-slot="{ processing }"
                    >
                        <input type="hidden" name="locale" :value="locale" />
                        <input type="hidden" name="key" :value="entry.key" />
                        <Button type="submit" variant="ghost" :disabled="processing">
                            {{ t('Restore default') }}
                        </Button>
                    </Form>
                </li>
            </ul>
        </div>
    </PanelLayout>
</template>
