<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import { validateRequired } from '../../lib/validation';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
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

type PermissionOption = {
    name: string;
    label: string;
    group_name: string;
};

const props = defineProps<{
    roles: RoleRow[];
    permissions: PermissionOption[];
    canManage: boolean;
}>();

const t = useTranslator();

const editingId = ref<number | null>(null);

const roleForm = ref<any>(null);
const editForms = ref<Record<number, any>>({});

function validateRole() {
    return validateRequired(roleForm.value, ['name', 'label']);
}
function validateEditRole(id: number) {
    return validateRequired(editForms.value[id], ['name', 'label']);
}

const permissionGroups = computed(() => {
    const groups: Record<string, PermissionOption[]> = {};
    for (const permission of props.permissions) {
        if (!groups[permission.group_name]) groups[permission.group_name] = [];
        groups[permission.group_name].push(permission);
    }
    return Object.entries(groups);
});

function toggleEdit(id: number) {
    editingId.value = editingId.value === id ? null : id;
}

function isChecked(list: string[], name: string) {
    return list.includes(name);
}
</script>

<template>
    <PanelLayout :title="t('Roles')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Roles') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Access profiles and the permissions granted to each role.') }}</p>
        </header>

        <!-- Create role -->
        <section v-if="canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-lg font-semibold text-zinc-900">{{ t('Create role') }}</h2>
            <Form action="/admin/roles" method="post" ref="roleForm" :on-before="validateRole" class="space-y-4" v-slot="{ errors, processing }">
                <div class="grid gap-4 md:grid-cols-2">
                    <label class="text-sm">
                        <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Name') }}</span>
                        <input name="name" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                        <p v-if="errors.name" class="mt-1 text-sm text-red-600">{{ errors.name }}</p>
                    </label>
                    <label class="text-sm">
                        <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Label') }}</span>
                        <input name="label" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                        <p v-if="errors.label" class="mt-1 text-sm text-red-600">{{ errors.label }}</p>
                    </label>
                </div>
                <label class="text-sm">
                    <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Description') }}</span>
                    <textarea name="description" rows="2" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm"></textarea>
                    <p v-if="errors.description" class="mt-1 text-sm text-red-600">{{ errors.description }}</p>
                </label>

                <div>
                    <h3 class="mb-2 text-sm font-semibold text-zinc-900">{{ t('Permissions') }}</h3>
                    <div v-for="[group, items] in permissionGroups" :key="group" class="mb-3">
                        <p class="mb-1 text-xs font-medium text-zinc-500">{{ group }}</p>
                        <div class="flex flex-wrap gap-2">
                            <label v-for="permission in items" :key="permission.name" class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 px-2 py-1 text-xs">
                                <input type="checkbox" name="permissions[]" :value="permission.name" class="size-3.5" />
                                {{ permission.label }}
                            </label>
                        </div>
                    </div>
                </div>

                <p v-if="errors.permissions" class="text-sm text-red-600">{{ errors.permissions }}</p>

                <Button type="submit" variant="secondary" :disabled="processing">{{ t('Create role') }}</Button>
            </Form>
        </section>

        <!-- Role list -->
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
                    <div v-if="canManage" class="flex gap-2">
                        <Button variant="ghost" @click="toggleEdit(role.id)">{{ editingId === role.id ? t('Close') : t('Edit') }}</Button>
                        <Form v-if="!role.is_system" :action="`/admin/roles/${role.id}/delete`" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
                        </Form>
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

                <!-- Edit form -->
                <div v-if="canManage && editingId === role.id" class="border-t border-zinc-100 p-5">
                    <Form :action="`/admin/roles/${role.id}/update`" method="post" :ref="(el: any) => (editForms[role.id] = el)" :on-before="() => validateEditRole(role.id)" class="space-y-4" v-slot="{ errors, processing }">
                        <div class="grid gap-4 md:grid-cols-2">
                            <label class="text-sm">
                                <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Name') }}</span>
                                <input name="name" type="text" :value="role.name" :disabled="role.is_system" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm disabled:bg-zinc-100" />
                                <p v-if="errors.name" class="mt-1 text-sm text-red-600">{{ errors.name }}</p>
                            </label>
                            <label class="text-sm">
                                <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Label') }}</span>
                                <input name="label" type="text" :value="role.label" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm" />
                                <p v-if="errors.label" class="mt-1 text-sm text-red-600">{{ errors.label }}</p>
                            </label>
                        </div>
                        <label class="text-sm">
                            <span class="mb-1 block text-xs font-medium text-zinc-600">{{ t('Description') }}</span>
                            <textarea name="description" rows="2" class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm">{{ role.description ?? '' }}</textarea>
                            <p v-if="errors.description" class="mt-1 text-sm text-red-600">{{ errors.description }}</p>
                        </label>

                        <div>
                            <h3 class="mb-2 text-sm font-semibold text-zinc-900">{{ t('Permissions') }}</h3>
                            <div v-for="[group, items] in permissionGroups" :key="group" class="mb-3">
                                <p class="mb-1 text-xs font-medium text-zinc-500">{{ group }}</p>
                                <div class="flex flex-wrap gap-2">
                                    <label v-for="permission in items" :key="permission.name" class="inline-flex items-center gap-1.5 rounded-lg border border-zinc-200 px-2 py-1 text-xs">
                                        <input type="checkbox" name="permissions[]" :value="permission.name" :checked="isChecked(role.permissions, permission.name)" class="size-3.5" />
                                        {{ permission.label }}
                                    </label>
                                </div>
                            </div>
                        </div>

                        <p v-if="errors.permissions" class="text-sm text-red-600">{{ errors.permissions }}</p>

                        <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save') }}</Button>
                    </Form>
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
