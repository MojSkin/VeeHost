<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import { validateRequired } from '../../lib/validation';

import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type LocaleOption = {
    code: string;
    name: string;
    direction: string;
    calendar: string;
    file_backed: boolean;
};

type Entry = {
    key: string;
    value: string;
    overridden: boolean;
};

const props = defineProps<{
    locales: LocaleOption[];
    currentLocale: string;
    entries: Entry[];
}>();

const t = useTranslator();
const current = computed(() => props.locales.find((option) => option.code === props.currentLocale));

const edits = ref<Record<string, string>>({});
for (const entry of props.entries) {
    edits.value[entry.key] = entry.value;
}

const changesJson = ref('');
function prepareSubmit() {
    changesJson.value = JSON.stringify(edits.value);
}

const localeForm = ref<any>(null);
const newLocaleForm = ref<any>(null);
function validateLocale() {
    return validateRequired(localeForm.value, ['name']);
}
function validateNewLocale() {
    return validateRequired(newLocaleForm.value, ['code', 'name']);
}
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
                :aria-current="option.code === currentLocale ? 'page' : undefined"
                :class="
                    option.code === currentLocale
                        ? 'rounded-lg bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white'
                        : 'rounded-lg bg-white px-3 py-1.5 text-sm font-medium text-zinc-700 ring-1 ring-zinc-200 ring-inset hover:bg-zinc-50'
                "
            >
                {{ option.name }}
            </Link>
        </nav>

        <p class="mb-4 text-sm text-zinc-600">
            {{ t('Editing :language (:code)', { language: current?.name ?? currentLocale, code: currentLocale }) }}
        </p>

        <section class="mb-6 rounded-xl border border-zinc-200 bg-white p-4 shadow-xs">
            <h2 class="mb-3 text-sm font-semibold text-zinc-900">{{ t('Language settings') }}</h2>
            <Form action="/admin/translations/locale" method="post" ref="localeForm" :on-before="validateLocale" class="grid gap-3 md:grid-cols-4 md:items-end" v-slot="{ errors, processing }">
                <input type="hidden" name="code" :value="currentLocale" />
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Name') }}</span>
                    <input name="name" type="text" :value="current?.name ?? currentLocale" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                    <p v-if="errors.name" class="mt-1 text-sm text-red-600">{{ errors.name }}</p>
                </label>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Calendar') }}</span>
                    <select name="calendar" :value="current?.calendar ?? 'gregorian'" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm">
                        <option value="gregorian">{{ t('Gregorian') }}</option>
                        <option value="jalali">{{ t('Jalali') }}</option>
                    </select>
                    <p v-if="errors.calendar" class="mt-1 text-sm text-red-600">{{ errors.calendar }}</p>
                </label>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Direction') }}</span>
                    <select name="direction" :value="current?.direction ?? 'ltr'" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm">
                        <option value="ltr">{{ t('LTR') }}</option>
                        <option value="rtl">{{ t('RTL') }}</option>
                    </select>
                    <p v-if="errors.direction" class="mt-1 text-sm text-red-600">{{ errors.direction }}</p>
                </label>
                <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save language') }}</Button>
            </Form>

            <Form action="/admin/translations/locale" method="post" ref="newLocaleForm" :on-before="validateNewLocale" class="mt-4 grid gap-3 border-t border-zinc-200 pt-4 md:grid-cols-5 md:items-end" v-slot="{ errors, processing }">
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('New language code') }}</span>
                    <input name="code" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                    <p v-if="errors.code" class="mt-1 text-sm text-red-600">{{ errors.code }}</p>
                </label>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Name') }}</span>
                    <input name="name" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                    <p v-if="errors.name" class="mt-1 text-sm text-red-600">{{ errors.name }}</p>
                </label>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Calendar') }}</span>
                    <select name="calendar" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm">
                        <option value="gregorian">{{ t('Gregorian') }}</option>
                        <option value="jalali">{{ t('Jalali') }}</option>
                    </select>
                </label>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Direction') }}</span>
                    <select name="direction" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm">
                        <option value="ltr">{{ t('LTR') }}</option>
                        <option value="rtl">{{ t('RTL') }}</option>
                    </select>
                </label>
                <Button type="submit" variant="secondary" :disabled="processing">{{ t('Create language') }}</Button>
            </Form>

            <Form
                v-if="!current?.file_backed"
                action="/admin/translations/locale/delete"
                method="post"
                class="mt-4 border-t border-zinc-200 pt-4"
                v-slot="{ processing }"
            >
                <input type="hidden" name="code" :value="currentLocale" />
                <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete language') }}</Button>
            </Form>
            <p v-else class="mt-4 border-t border-zinc-200 pt-4 text-xs text-zinc-500">
                {{ t('This language is provided by a file and cannot be deleted.') }}
            </p>
        </section>

        <Form action="/admin/translations/bulk" method="post" v-slot="{ processing }" @submit="prepareSubmit">
            <input type="hidden" name="locale" :value="currentLocale" />
            <input type="hidden" name="changes" :value="changesJson" />
            <div class="mb-3 flex justify-end">
                <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save all') }}</Button>
            </div>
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
                        <label class="min-w-0">
                            <span class="sr-only">{{ t('Translation for :key', { key: entry.key }) }}</span>
                            <input
                                v-model="edits[entry.key]"
                                type="text"
                                dir="auto"
                                class="block w-full rounded-lg border-0 bg-white px-3 py-1.5 text-sm text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset focus:ring-2 focus:ring-indigo-600 focus:ring-inset focus-visible:outline-none"
                            />
                        </label>
                        <Form
                            v-if="entry.overridden"
                            action="/admin/translations/remove"
                            method="post"
                            class="contents"
                            v-slot="{ processing: removing }"
                        >
                            <input type="hidden" name="locale" :value="currentLocale" />
                            <input type="hidden" name="key" :value="entry.key" />
                            <Button type="submit" variant="ghost" :disabled="removing">
                                {{ t('Restore default') }}
                            </Button>
                        </Form>
                        <span v-else />
                    </li>
                </ul>
            </div>
        </Form>
    </PanelLayout>
</template>
