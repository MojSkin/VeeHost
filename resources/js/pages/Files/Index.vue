<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type Entry = {
    name: string;
    path: string;
    is_directory: boolean;
    size: number | null;
    modified_at: number | null;
};

type FileView = {
    path: string;
    content: string;
    size: number;
    editable: boolean;
};

const props = defineProps<{
    website: { id: number; name: string; slug: string };
    path: string;
    entries: Entry[];
    file: FileView | null;
    canManage: boolean;
}>();

const t = useTranslator();

function filesUrl(path: string): string {
    return path
        ? `/websites/${props.website.id}/files?path=${encodeURIComponent(path)}`
        : `/websites/${props.website.id}/files`;
}

function parentPath(path: string): string {
    const index = path.lastIndexOf('/');
    return index === -1 ? '' : path.slice(0, index);
}

function formatSize(size: number | null): string {
    if (size === null) return '';
    if (size < 1024) return `${size} B`;
    if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
    return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}
</script>

<template>
    <PanelLayout :title="t('Files')">
        <header class="mb-6">
            <div class="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h1 class="text-2xl font-semibold tracking-tight">{{ website.name }} — {{ t('Files') }}</h1>
                    <p class="mt-1 text-sm text-zinc-600">/{{ props.path }}</p>
                </div>
                <a :href="`/websites`" class="text-sm text-zinc-600 hover:text-zinc-900">{{ t('Back to websites') }}</a>
            </div>
        </header>

        <section v-if="file" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
                <h2 class="text-base font-semibold">{{ file.path }}</h2>
                <a :href="filesUrl(parentPath(file.path))" class="text-sm text-zinc-600 hover:text-zinc-900">
                    {{ t('Parent folder') }}
                </a>
            </div>

            <Form
                v-if="file.editable && canManage"
                :action="`/websites/${website.id}/files/write`"
                method="post"
                class="space-y-3"
                v-slot="{ errors, processing }"
            >
                <input type="hidden" name="path" :value="file.path" />
                <textarea
                    name="content"
                    :value="file.content"
                    rows="20"
                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 font-mono text-sm"
                ></textarea>
                <p v-if="errors.path" class="text-sm text-red-600">{{ errors.path }}</p>
                <p v-if="errors.content" class="text-sm text-red-600">{{ errors.content }}</p>
                <Button type="submit" :disabled="processing">{{ t('Save file') }}</Button>
            </Form>
            <pre v-else class="overflow-x-auto rounded-lg bg-zinc-50 p-4 text-sm">{{ file.content }}</pre>
        </section>

        <section v-else>
            <div class="mb-4 flex items-center gap-3">
                <a v-if="path" :href="filesUrl(parentPath(path))" class="text-sm text-zinc-600 hover:text-zinc-900">
                    {{ t('Parent folder') }}
                </a>
            </div>

            <EmptyState
                v-if="entries.length === 0"
                :title="t('This folder is empty')"
                :description="t('No files are available in this folder.')"
            />

            <ul
                v-else
                class="divide-y divide-zinc-100 overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs"
            >
                <li
                    v-for="entry in entries"
                    :key="entry.path"
                    class="flex items-center justify-between gap-3 px-4 py-3 text-sm"
                >
                    <a :href="filesUrl(entry.path)" class="font-medium text-zinc-800 hover:text-zinc-950">
                        {{ entry.name }}<span v-if="entry.is_directory">/</span>
                    </a>
                    <span class="text-xs text-zinc-500">
                        {{ entry.is_directory ? t('Folder') : formatSize(entry.size) }}
                    </span>
                </li>
            </ul>
        </section>
    </PanelLayout>
</template>
