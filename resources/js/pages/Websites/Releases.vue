<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type ReleaseRow = {
    id: number;
    version: string;
    path: string;
    commit_hash: string | null;
    status: string;
};

const props = defineProps<{ website: number; releases: ReleaseRow[] }>();
const t = useTranslator();

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'active') return 'success';
    if (status === 'pending') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Releases')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Releases') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Deploy a ZIP archive or Git repository and roll back releases.') }}</p>
            </div>
            <Link href="/websites" class="text-sm font-medium text-indigo-600 hover:text-indigo-700">{{ t('Back to websites') }}</Link>
        </header>

        <div class="mb-8 grid gap-5 lg:grid-cols-2">
            <section class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <h2 class="mb-4 text-base font-semibold">{{ t('Deploy a ZIP archive') }}</h2>
                <Form
                    :action="`/websites/${props.website}/deploy/zip`"
                    method="post"
                    class="flex flex-wrap items-end gap-3"
                    v-slot="{ errors, processing }"
                >
                    <div class="min-w-56 flex-1 space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('ZIP file') }}</label>
                        <input name="zip_file" type="file" accept=".zip,application/zip" class="block w-full text-sm text-zinc-600" />
                        <p v-if="errors.zip_file" class="text-xs text-red-600">{{ errors.zip_file }}</p>
                    </div>
                    <Button type="submit" :disabled="processing">{{ t('Deploy ZIP') }}</Button>
                </Form>
            </section>

            <section class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <h2 class="mb-4 text-base font-semibold">{{ t('Deploy from Git') }}</h2>
                <Form
                    :action="`/websites/${props.website}/deploy/git`"
                    method="post"
                    class="flex flex-wrap items-end gap-3"
                    v-slot="{ errors, processing }"
                >
                    <div class="min-w-56 flex-1 space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('Repository URL') }}</label>
                        <input
                            name="repo_url"
                            type="text"
                            placeholder="https://github.com/example/site.git"
                            class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                        />
                        <p v-if="errors.repo_url" class="text-xs text-red-600">{{ errors.repo_url }}</p>
                    </div>
                    <Button type="submit" :disabled="processing">{{ t('Deploy Git') }}</Button>
                </Form>
            </section>
        </div>

        <EmptyState
            v-if="props.releases.length === 0"
            :title="t('No releases yet')"
            :description="t('Deploy a ZIP archive or Git repository to create the first release.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Version') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Path') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Commit') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="release in props.releases" :key="release.id">
                            <td class="px-6 py-4 font-mono text-xs whitespace-nowrap">{{ release.version }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(release.status)">{{ release.status }}</Badge>
                            </td>
                            <td class="max-w-xs px-6 py-4 font-mono text-xs break-all text-zinc-600">{{ release.path }}</td>
                            <td class="px-6 py-4 font-mono text-xs whitespace-nowrap text-zinc-600">{{ release.commit_hash ?? '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Form
                                    v-if="release.status !== 'active'"
                                    :action="`/websites/${props.website}/releases/${release.id}/rollback`"
                                    method="post"
                                    v-slot="{ processing }"
                                >
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Rollback') }}</Button>
                                </Form>
                                <span v-else class="text-xs text-zinc-500">{{ t('Active release') }}</span>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
