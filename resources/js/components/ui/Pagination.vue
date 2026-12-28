<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed } from 'vue';

import { cn } from '../../lib/cn';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

const props = withDefaults(
    defineProps<{
        meta: PaginationMeta;
        path: string;
        query?: Record<string, string>;
    }>(),
    {
        query: () => ({}),
    },
);

const t = useTranslator();

const linkClass =
    'inline-flex h-9 min-w-9 items-center justify-center rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600';

const pages = computed(() => {
    const result: number[] = [];
    const start = Math.max(1, props.meta.currentPage - 2);
    const end = Math.min(props.meta.lastPage, props.meta.currentPage + 2);

    for (let page = start; page <= end; page += 1) {
        result.push(page);
    }

    return result;
});

function href(page: number): string {
    const params = new URLSearchParams(props.query);

    if (page > 1) {
        params.set('page', String(page));
    } else {
        params.delete('page');
    }

    const search = params.toString();

    return search ? `${props.path}?${search}` : props.path;
}
</script>

<template>
    <nav
        v-if="meta.total > 0"
        :aria-label="t('Pagination')"
        class="flex flex-wrap items-center justify-between gap-4 border-t border-zinc-200 px-6 py-4"
    >
        <p class="text-sm text-zinc-600" aria-live="polite">
            {{
                meta.from !== null && meta.to !== null
                    ? t('Showing :from to :to of :total results', { from: meta.from, to: meta.to, total: meta.total })
                    : t('Total results: :total', { total: meta.total })
            }}
        </p>
        <div class="flex items-center gap-1">
            <Link
                v-if="meta.currentPage > 1"
                :href="href(meta.currentPage - 1)"
                rel="prev"
                :class="cn(linkClass, 'text-zinc-700 hover:bg-zinc-100')"
            >
                {{ t('Previous') }}
            </Link>
            <span v-else aria-disabled="true" :class="cn(linkClass, 'text-zinc-300')">{{ t('Previous') }}</span>

            <Link
                v-for="page in pages"
                :key="page"
                :href="href(page)"
                :aria-current="page === meta.currentPage ? 'page' : undefined"
                :aria-label="t('Page :page', { page })"
                :class="
                    cn(
                        linkClass,
                        page === meta.currentPage ? 'bg-indigo-600 text-white' : 'text-zinc-700 hover:bg-zinc-100',
                    )
                "
            >
                {{ page }}
            </Link>

            <Link
                v-if="meta.currentPage < meta.lastPage"
                :href="href(meta.currentPage + 1)"
                rel="next"
                :class="cn(linkClass, 'text-zinc-700 hover:bg-zinc-100')"
            >
                {{ t('Next') }}
            </Link>
            <span v-else aria-disabled="true" :class="cn(linkClass, 'text-zinc-300')">{{ t('Next') }}</span>
        </div>
    </nav>
</template>
