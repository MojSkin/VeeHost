<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import { validateRequired } from '../../lib/validation';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type DatabaseUserRow = {
    id: number;
    username: string;
    host: string;
    status: string;
};

type GrantRow = {
    id: number;
    database_user_id: number;
    username: string;
    privilege: string;
};

type BackupRow = {
    id: number;
    file_path: string;
    size_bytes: number | null;
    status: string;
};

type DatabaseRow = {
    id: number;
    name: string;
    engine: string;
    engine_label: string;
    charset: string | null;
    path: string | null;
    status: string;
    size_bytes: number | null;
    website_id: number | null;
    website_name: string | null;
    host: string | null;
    port: number | null;
    supports_users: boolean;
    users: DatabaseUserRow[];
    grants: GrantRow[];
    backups: BackupRow[];
    backup_schedule: { frequency: string; retention: number; enabled: boolean } | null;
};

type WebsiteOption = {
    id: number;
    name: string;
    slug: string;
};

const props = defineProps<{
    databases: DatabaseRow[];
    websites: WebsiteOption[];
    engines: string[];
    privileges: string[];
    canManage: boolean;
}>();

const t = useTranslator();

const revealed = ref<Record<number, boolean>>({});
const passwords = ref<Record<number, string>>({});

async function toggleReveal(userId: number) {
    if (!revealed.value[userId] && passwords.value[userId] === undefined) {
        try {
            const response = await fetch(`/database-users/${userId}/password`, {
                headers: { Accept: 'application/json' },
            });
            if (response.ok) {
                const data = await response.json();
                passwords.value[userId] = data.password ?? '';
            }
        } catch {
            passwords.value[userId] = '';
        }
    }
    revealed.value[userId] = !revealed.value[userId];
}

function copyText(value: string) {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
        void navigator.clipboard.writeText(value);
    }
}

const createDbForm = ref<any>(null);
const rotateForms = ref<Record<number, any>>({});
const createUserForms = ref<Record<number, any>>({});
const importForms = ref<Record<number, any>>({});

function validateCreateDb() {
    return validateRequired(createDbForm.value, ['name']);
}
function validateRotate(userId: number) {
    return validateRequired(rotateForms.value[userId], ['password']);
}
function validateCreateUser(dbId: number) {
    return validateRequired(createUserForms.value[dbId], ['username']);
}
function validateImport(dbId: number) {
    return validateRequired(importForms.value[dbId], ['file_path']);
}

const selectedWebsiteId = ref<number | null>(props.websites[0]?.id ?? null);
const createAction = computed(() =>
    selectedWebsiteId.value === null ? '' : `/websites/${selectedWebsiteId.value}/databases`,
);

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'active') return 'success';
    if (status === 'pending') return 'warning';
    if (status === 'provisioning') return 'accent';
    return 'neutral';
}

function formatSize(size: number | null): string {
    if (size === null) return '—';
    if (size < 1024) return `${size} B`;
    if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
    return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}
</script>

<template>
    <PanelLayout :title="t('Databases')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Databases') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Manage databases, database users and grants for your websites.') }}
            </p>
        </header>

        <section
            v-if="canManage && websites.length > 0"
            class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs"
        >
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a database') }}</h2>
            <Form
                :action="createAction"
                method="post"
                ref="createDbForm"
                :on-before="validateCreateDb"
                class="grid gap-4 sm:grid-cols-2"
                v-slot="{ errors, processing }"
            >
                <div class="space-y-1.5">
                    <label for="website_id" class="block text-sm font-medium text-zinc-800">{{ t('Website') }}</label>
                    <select
                        id="website_id"
                        v-model="selectedWebsiteId"
                        name="website_id"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    >
                        <option v-for="website in websites" :key="website.id" :value="website.id">
                            {{ website.name }}
                        </option>
                    </select>
                </div>
                <div class="space-y-1.5">
                    <label for="name" class="block text-sm font-medium text-zinc-800">{{ t('Name') }}</label>
                    <input
                        id="name"
                        name="name"
                        type="text"
                        placeholder="app_db"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.name" class="text-sm text-red-600">{{ errors.name }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="engine" class="block text-sm font-medium text-zinc-800">{{ t('Engine') }}</label>
                    <select
                        id="engine"
                        name="engine"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    >
                        <option v-for="engine in engines" :key="engine" :value="engine">{{ engine }}</option>
                    </select>
                    <p v-if="errors.engine" class="text-sm text-red-600">{{ errors.engine }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="charset" class="block text-sm font-medium text-zinc-800">
                        {{ t('Charset') }} <span class="text-xs text-zinc-500">({{ t('optional') }})</span>
                    </label>
                    <input
                        id="charset"
                        name="charset"
                        type="text"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.charset" class="text-sm text-red-600">{{ errors.charset }}</p>
                </div>
                <div class="flex items-end sm:col-span-2">
                    <Button type="submit" :disabled="processing">{{ t('Create database') }}</Button>
                </div>
            </Form>
        </section>

        <p v-else-if="canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 text-sm text-zinc-600">
            {{ t('Create a website before adding a database.') }}
        </p>

        <EmptyState
            v-if="databases.length === 0"
            :title="t('No databases yet')"
            :description="t('Create a database for a website to manage its users and grants.')"
        />

        <div v-else class="space-y-5">
            <article
                v-for="database in databases"
                :key="database.id"
                class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs"
            >
                <div class="flex flex-wrap items-start justify-between gap-4 border-b border-zinc-100 p-5">
                    <div>
                        <div class="flex items-center gap-2">
                            <h2 class="text-lg font-semibold">{{ database.name }}</h2>
                            <Badge :variant="statusVariant(database.status)">{{ database.status }}</Badge>
                        </div>
                        <p class="mt-1 text-sm text-zinc-600">
                            {{ database.engine_label }}
                            <span v-if="database.website_name"> · {{ database.website_name }}</span>
                            <span v-if="database.charset"> · {{ database.charset }}</span>
                            <span v-if="database.size_bytes !== null"> · {{ formatSize(database.size_bytes) }}</span>
                        </p>
                        <p v-if="database.path" class="mt-1 font-mono text-xs text-zinc-500">{{ database.path }}</p>
                        <p v-else-if="database.host" class="mt-1 text-xs text-zinc-500">
                            {{ database.host }}<span v-if="database.port">:{{ database.port }}</span>
                        </p>
                    </div>
                    <Form
                        v-if="canManage"
                        :action="`/databases/${database.id}/delete`"
                        method="post"
                        v-slot="{ processing }"
                    >
                        <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
                    </Form>
                </div>

                <div class="grid gap-5 p-5 md:grid-cols-2">
                    <div>
                        <h3 class="mb-2 text-sm font-semibold">{{ t('Users') }}</h3>
                        <p v-if="!database.supports_users" class="text-sm text-zinc-500">
                            {{ t('SQLite databases use file permissions instead of server users.') }}
                        </p>
                        <template v-else>
                            <ul v-if="database.users.length" class="space-y-2">
                                <li
                                    v-for="user in database.users"
                                    :key="user.id"
                                    class="rounded-lg bg-zinc-50 px-3 py-2 text-sm"
                                >
                                    <div class="flex items-center justify-between gap-3">
                                        <span>
                                            {{ user.username
                                            }}<span class="text-xs text-zinc-500">@{{ user.host }}</span>
                                        </span>
                                    </div>
                                    <div class="mt-2 space-y-1 text-xs text-zinc-600">
                                        <div class="flex items-center gap-2">
                                            <span class="font-medium">{{ t('Host') }}:</span>
                                            <span class="font-mono">{{ database.host ?? user.host }}</span>
                                            <button type="button" class="text-blue-600" @click="copyText(database.host ?? user.host)">{{ t('Copy') }}</button>
                                        </div>
                                        <div v-if="database.port" class="flex items-center gap-2">
                                            <span class="font-medium">{{ t('Port') }}:</span>
                                            <span class="font-mono">{{ database.port }}</span>
                                            <button type="button" class="text-blue-600" @click="copyText(String(database.port))">{{ t('Copy') }}</button>
                                        </div>
                                        <div class="flex items-center gap-2">
                                            <span class="font-medium">{{ t('Username') }}:</span>
                                            <span class="font-mono">{{ user.username }}</span>
                                            <button type="button" class="text-blue-600" @click="copyText(user.username)">{{ t('Copy') }}</button>
                                        </div>
                                        <div class="flex items-center gap-2">
                                            <span class="font-medium">{{ t('Password') }}:</span>
                                            <span class="font-mono">{{ revealed[user.id] ? (passwords[user.id] ?? '') : '••••••••' }}</span>
                                            <button type="button" class="text-blue-600" @click="toggleReveal(user.id)">
                                                {{ revealed[user.id] ? t('Hide') : t('Reveal') }}
                                            </button>
                                            <button
                                                v-if="revealed[user.id] && passwords[user.id]"
                                                type="button"
                                                class="text-blue-600"
                                                @click="copyText(passwords[user.id])"
                                            >
                                                {{ t('Copy') }}
                                            </button>
                                        </div>
                                    </div>
                                    <div class="flex flex-wrap items-center gap-2">
                                            <Badge :variant="statusVariant(user.status)">{{ user.status }}</Badge>
                                            <Form
                                                v-if="canManage"
                                                :action="`/database-users/${user.id}/delete`"
                                                method="post"
                                                v-slot="{ processing }"
                                            >
                                                <Button type="submit" variant="ghost" :disabled="processing">
                                                    {{ t('Delete user') }}
                                                </Button>
                                            </Form>
                                        </div>
                                    <Form
                                        v-if="canManage && user.status === 'failed'"
                                        :action="`/database-users/${user.id}/retry-password-rotation`"
                                        method="post"
                                        class="mt-2"
                                        v-slot="{ processing }"
                                    >
                                        <Button type="submit" variant="secondary" :disabled="processing">
                                            {{ t('Retry rotation') }}
                                        </Button>
                                    </Form>
                                    <Form
                                        v-if="canManage"
                                        :action="`/database-users/${user.id}/rotate-password`"
                                        method="post"
                                        :ref="(el: any) => (rotateForms[user.id] = el)"
                                        :on-before="() => validateRotate(user.id)"
                                        class="mt-2 flex flex-wrap items-end gap-2"
                                        v-slot="{ errors, processing }"
                                    >
                                        <div class="min-w-0 flex-1 space-y-1">
                                            <label
                                                :for="`rotate-password-${user.id}`"
                                                class="block text-xs font-medium text-zinc-600"
                                            >
                                                {{ t('New password') }}
                                            </label>
                                            <input
                                                :id="`rotate-password-${user.id}`"
                                                name="password"
                                                type="password"
                                                autocomplete="new-password"
                                                class="block w-full rounded-lg border border-zinc-300 px-3 py-1.5 text-sm"
                                            />
                                            <p v-if="errors.password" class="text-sm text-red-600">
                                                {{ errors.password }}
                                            </p>
                                        </div>
                                        <Button type="submit" variant="secondary" :disabled="processing">
                                            {{ t('Rotate password') }}
                                        </Button>
                                    </Form>
                                </li>
                            </ul>
                            <p v-else class="text-sm text-zinc-500">{{ t('No users yet.') }}</p>

                            <Form
                                v-if="canManage"
                                :action="`/databases/${database.id}/users`"
                                method="post"
                                :ref="(el: any) => (createUserForms[database.id] = el)"
                                :on-before="() => validateCreateUser(database.id)"
                                class="mt-3 grid gap-2 sm:grid-cols-2"
                                v-slot="{ errors, processing }"
                            >
                                <div class="space-y-1">
                                    <label
                                        :for="`username-${database.id}`"
                                        class="block text-xs font-medium text-zinc-600"
                                    >
                                        {{ t('Username') }}
                                    </label>
                                    <input
                                        :id="`username-${database.id}`"
                                        name="username"
                                        type="text"
                                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                    />
                                    <p v-if="errors.username" class="text-sm text-red-600">{{ errors.username }}</p>
                                </div>
                                <div class="space-y-1">
                                    <label
                                        :for="`password-${database.id}`"
                                        class="block text-xs font-medium text-zinc-600"
                                    >
                                        {{ t('Password') }}
                                    </label>
                                    <input
                                        :id="`password-${database.id}`"
                                        name="password"
                                        type="password"
                                        autocomplete="new-password"
                                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                    />
                                    <p v-if="errors.password" class="text-sm text-red-600">{{ errors.password }}</p>
                                </div>
                                <div class="space-y-1">
                                    <label :for="`host-${database.id}`" class="block text-xs font-medium text-zinc-600">
                                        {{ t('Host') }}
                                    </label>
                                    <input
                                        :id="`host-${database.id}`"
                                        name="host"
                                        type="text"
                                        value="localhost"
                                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                    />
                                    <p v-if="errors.host" class="text-sm text-red-600">{{ errors.host }}</p>
                                </div>
                                <div class="flex items-end">
                                    <Button type="submit" variant="secondary" :disabled="processing">
                                        {{ t('Create user') }}
                                    </Button>
                                </div>
                            </Form>
                        </template>
                    </div>

                    <div>
                        <h3 class="mb-2 text-sm font-semibold">{{ t('Grants') }}</h3>
                        <p v-if="!database.supports_users" class="text-sm text-zinc-500">
                            {{ t('SQLite databases do not use server grants.') }}
                        </p>
                        <template v-else>
                            <ul v-if="database.grants.length" class="space-y-2">
                                <li
                                    v-for="grant in database.grants"
                                    :key="grant.id"
                                    class="flex items-center justify-between gap-3 rounded-lg bg-zinc-50 px-3 py-2 text-sm"
                                >
                                    <span>
                                        {{ grant.username }}
                                        <span class="text-xs text-zinc-500">({{ grant.privilege }})</span>
                                    </span>
                                    <Form
                                        v-if="canManage"
                                        :action="`/database-permissions/${grant.id}/delete`"
                                        method="post"
                                        v-slot="{ processing }"
                                    >
                                        <Button type="submit" variant="ghost" :disabled="processing">
                                            {{ t('Revoke') }}
                                        </Button>
                                    </Form>
                                </li>
                            </ul>
                            <p v-else class="text-sm text-zinc-500">{{ t('No grants yet.') }}</p>

                            <Form
                                v-if="canManage && database.users.length"
                                :action="`/databases/${database.id}/grants`"
                                method="post"
                                class="mt-3 flex flex-wrap items-end gap-2"
                                v-slot="{ errors, processing }"
                            >
                                <div class="min-w-40 flex-1 space-y-1">
                                    <label
                                        :for="`grant-user-${database.id}`"
                                        class="block text-xs font-medium text-zinc-600"
                                    >
                                        {{ t('User') }}
                                    </label>
                                    <select
                                        :id="`grant-user-${database.id}`"
                                        name="database_user_id"
                                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                    >
                                        <option v-for="user in database.users" :key="user.id" :value="user.id">
                                            {{ user.username }}
                                        </option>
                                    </select>
                                    <p v-if="errors.database_user_id" class="text-sm text-red-600">
                                        {{ errors.database_user_id }}
                                    </p>
                                </div>
                                <div class="space-y-1">
                                    <label
                                        :for="`grant-privilege-${database.id}`"
                                        class="block text-xs font-medium text-zinc-600"
                                    >
                                        {{ t('Privilege') }}
                                    </label>
                                    <select
                                        :id="`grant-privilege-${database.id}`"
                                        name="privilege"
                                        class="rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                    >
                                        <option v-for="privilege in privileges" :key="privilege" :value="privilege">
                                            {{ privilege }}
                                        </option>
                                    </select>
                                    <p v-if="errors.privilege" class="text-sm text-red-600">{{ errors.privilege }}</p>
                                </div>
                                <Button type="submit" variant="secondary" :disabled="processing">
                                    {{ t('Add grant') }}
                                </Button>
                            </Form>
                            <p v-else-if="canManage && database.supports_users" class="mt-3 text-xs text-zinc-500">
                                {{ t('Create a user before adding a grant.') }}
                            </p>
                        </template>
                    </div>
                </div>

                <div class="border-t border-zinc-100 p-5">
                    <h3 class="mb-2 text-sm font-semibold">{{ t('Backups') }}</h3>
                    <Form
                        v-if="canManage"
                        :action="`/databases/${database.id}/backups`"
                        method="post"
                        class="mb-3"
                        v-slot="{ processing }"
                    >
                        <Button type="submit" variant="secondary" :disabled="processing">
                            {{ t('Create backup') }}
                        </Button>
                    </Form>
                    <ul v-if="database.backups.length" class="space-y-2">
                        <li
                            v-for="backup in database.backups"
                            :key="backup.id"
                            class="flex items-center justify-between gap-3 rounded-lg bg-zinc-50 px-3 py-2 text-sm"
                        >
                            <span class="truncate font-mono text-xs">{{ backup.file_path }}</span>
                            <div class="flex items-center gap-2">
                                <a
                                    v-if="canManage"
                                    :href="`/database-backups/${backup.id}/download`"
                                    class="text-sm text-blue-600 hover:text-blue-700"
                                >
                                    {{ t('Download') }}
                                </a>
                                <Badge :variant="statusVariant(backup.status)">{{ backup.status }}</Badge>
                                <Form
                                    v-if="canManage"
                                    :action="`/database-backups/${backup.id}/restore`"
                                    method="post"
                                    v-slot="{ processing }"
                                >
                                    <Button type="submit" variant="secondary" :disabled="processing">
                                        {{ t('Restore') }}
                                    </Button>
                                </Form>
                                <Form
                                    v-if="canManage"
                                    :action="`/database-backups/${backup.id}/delete`"
                                    method="post"
                                    v-slot="{ processing }"
                                >
                                    <Button type="submit" variant="ghost" :disabled="processing">
                                        {{ t('Delete') }}
                                    </Button>
                                </Form>
                            </div>
                        </li>
                    </ul>
                    <p v-else class="text-sm text-zinc-500">{{ t('No backups yet.') }}</p>
                </div>

                <div class="border-t border-zinc-100 p-5">
                    <h3 class="mb-2 text-sm font-semibold">{{ t('Import / Export') }}</h3>
                    <div class="flex flex-wrap items-center gap-3">
                        <Form
                            v-if="canManage"
                            :action="`/databases/${database.id}/export`"
                            method="post"
                            v-slot="{ processing }"
                        >
                            <Button type="submit" variant="secondary" :disabled="processing">
                                {{ t('Export SQL dump') }}
                            </Button>
                        </Form>
                        <Form
                            v-if="canManage"
                            :action="`/databases/${database.id}/import`"
                            method="post"
                            class="flex flex-wrap items-end gap-2"
                            :ref="(el: any) => (importForms[database.id] = el)"
                            :on-before="() => validateImport(database.id)"
                            v-slot="{ errors, processing }"
                        >
                            <div class="min-w-0 flex-1 space-y-1">
                                <label :for="`dump-${database.id}`" class="block text-xs font-medium text-zinc-600">
                                    {{ t('Dump file path') }}
                                </label>
                                <input
                                    :id="`dump-${database.id}`"
                                    name="file_path"
                                    type="text"
                                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                />
                                <input
                                    :id="`sql-file-${database.id}`"
                                    name="sql_file"
                                    type="file"
                                    accept=".sql,.txt"
                                    class="block w-full text-sm text-zinc-600"
                                />
                                <p v-if="errors.file_path" class="text-sm text-red-600">{{ errors.file_path }}</p>
                                <p v-if="errors.sql_file" class="text-sm text-red-600">{{ errors.sql_file }}</p>
                            </div>
                            <Button type="submit" variant="secondary" :disabled="processing">
                                {{ t('Import SQL dump') }}
                            </Button>
                        </Form>
                    </div>
                </div>
            </article>
        </div>
    </PanelLayout>
</template>
