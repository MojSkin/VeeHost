<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref, watch } from 'vue';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import Pagination from '../../components/ui/Pagination.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

type UserRow = {
    id: number;
    name: string;
    email: string;
    roles: string[];
    joined_at: string;
};

const props = defineProps<{
    users: UserRow[];
    filters: { q: string };
    pagination: PaginationMeta;
}>();

const t = useTranslator();
const search = ref(props.filters.q);

watch(
    () => props.filters.q,
    (value) => {
        search.value = value;
    },
);

function submit() {
    const term = search.value.trim();

    router.get('/admin/users', term ? { q: term } : {}, { preserveState: true, replace: true });
}

function clear() {
    search.value = '';
    router.get('/admin/users', {}, { preserveState: true, replace: true });
}

function joined(value: string) {
    const date = new Date(value);

    return Number.isNaN(date.getTime()) ? value : date.toLocaleDateString();
}
</script>

<template>
    <PanelLayout :title="t('Users')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-4">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Users') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('View the accounts registered on the platform.') }}</p>
            </div>
        </header>

        <section class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <form
                role="search"
                class="flex flex-wrap items-center gap-2 border-b border-zinc-200 p-4"
                @submit.prevent="submit"
            >
                <label for="user-search" class="sr-only">{{ t('Search users') }}</label>
                <input
                    id="user-search"
                    v-model="search"
                    name="q"
                    type="search"
                    :placeholder="t('Search by name or email')"
                    :maxlength="100"
                    class="h-10 min-w-0 flex-1 rounded-lg border-0 bg-white px-3 text-sm text-zinc-900 ring-1 ring-zinc-300 ring-inset placeholder:text-zinc-400 focus:ring-2 focus:ring-indigo-600 focus:outline-none"
                />
                <Button type="submit">{{ t('Search') }}</Button>
                <Button v-if="filters.q" type="button" variant="ghost" @click="clear">{{ t('Clear') }}</Button>
            </form>

            <EmptyState
                v-if="users.length === 0"
                :title="filters.q ? t('No users match your search') : t('No users yet')"
                :description="
                    filters.q
                        ? t('Try a different name or email address.')
                        : t('Accounts will appear here after registration.')
                "
            />

            <div v-else class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Email') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Roles') }}</th>
                            <th scope="col" class="px-6 py-3 text-start">{{ t('Joined') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="user in users" :key="user.id" class="hover:bg-zinc-50/60">
                            <td class="px-6 py-4 font-medium whitespace-nowrap text-zinc-900">{{ user.name }}</td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600">{{ user.email }}</td>
                            <td class="px-6 py-4">
                                <span v-if="user.roles.length === 0" class="text-zinc-400">—</span>
                                <span v-else class="flex flex-wrap gap-1.5">
                                    <Badge v-for="role in user.roles" :key="role" variant="accent">{{ role }}</Badge>
                                </span>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                {{ joined(user.joined_at) }}
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <Pagination :meta="pagination" path="/admin/users" :query="filters.q ? { q: filters.q } : {}" />
        </section>
    </PanelLayout>
</template>
