<script setup lang="ts">
import Badge from '../../components/ui/Badge.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type RoleRow = {
    id: number;
    name: string;
    label: string;
    description: string | null;
    is_system: boolean;
    permissions: string[];
};

const props = defineProps<{
    roles: RoleRow[];
}>();

const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('Roles')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Roles') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Access profiles and the permissions granted to each role.') }}</p>
        </header>

        <section class="space-y-4">
            <article
                v-for="role in props.roles"
                :key="role.id"
                class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs"
            >
                <div class="flex flex-wrap items-start justify-between gap-4 border-b border-zinc-100 p-5">
                    <div>
                        <div class="flex items-center gap-2">
                            <h2 class="text-lg font-semibold text-zinc-900">{{ role.label }}</h2>
                            <Badge v-if="role.is_system" variant="neutral">{{ t('System') }}</Badge>
                        </div>
                        <p class="mt-1 text-xs text-zinc-500">{{ role.name }}</p>
                        <p v-if="role.description" class="mt-2 text-sm text-zinc-600">{{ role.description }}</p>
                    </div>
                </div>
                <div class="p-5">
                    <h3 class="mb-2 text-sm font-semibold text-zinc-900">{{ t('Permissions') }}</h3>
                    <div v-if="role.permissions.length === 0" class="text-sm text-zinc-400">—</div>
                    <div v-else class="flex flex-wrap gap-1.5">
                        <Badge v-for="permission in role.permissions" :key="permission" variant="accent">
                            {{ permission }}
                        </Badge>
                    </div>
                </div>
            </article>

            <div
                v-if="props.roles.length === 0"
                class="rounded-xl border border-zinc-200 bg-white px-4 py-6 text-center text-sm text-zinc-500"
            >
                {{ t('No roles yet.') }}
            </div>
        </section>
    </PanelLayout>
</template>
