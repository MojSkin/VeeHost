<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { computed, ref } from 'vue';

import Badge from '../../components/ui/Badge.vue';
import { validateRequired } from '../../lib/validation';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type DomainRow = {
    id: number;
    name: string;
    kind: string;
    status: string;
    ssl_enabled: boolean;
    ssl_certificate_id: number | null;
    ssl_status: string | null;
    ssl_expires_at: string | null;
};

type WebsiteRow = {
    id: number;
    name: string;
    slug: string;
    primary_domain: string | null;
    website_type: string;
    runtime: string | null;
    document_root: string;
    status: string;
    php_version: string | null;
    upstream_port: number | null;
    node_id: number | null;
    domains: DomainRow[];
    quota: {
        max_databases: number;
        max_processes: number;
        max_cron_jobs: number;
        databases: number;
        processes: number;
        cron_jobs: number;
    };
};

type RuntimeProfile = {
    id: number;
    name: string;
    kind: string;
    version: string | null;
};

type NodeOption = {
    id: number;
    name: string;
    status: string;
};

type TenantOption = {
    id: number;
    name: string;
    slug: string;
};

const props = defineProps<{
    websites: WebsiteRow[];
    websiteTypes: string[];
    runtimeProfiles: RuntimeProfile[];
    tenants: TenantOption[];
    nodes: NodeOption[];
    canManage: boolean;
}>();

const t = useTranslator();

const websiteForm = ref<any>(null);
const editingId = ref<number | null>(null);
const editingWebsite = computed(() => props.websites.find((website) => website.id === editingId.value) ?? null);

function toggleEdit(id: number) {
    editingId.value = editingId.value === id ? null : id;
}
const domainForms = ref<Record<number, any>>({});

function validateWebsite() {
    return validateRequired(websiteForm.value, ['name', 'document_root']);
}
function validateDomain(websiteId: number) {
    return validateRequired(domainForms.value[websiteId], ['name']);
}

const documentRootInput = ref<HTMLInputElement | null>(null);
function onWebsiteTypeChange(event: Event) {
    const value = (event.target as HTMLSelectElement).value;
    if (documentRootInput.value) {
        documentRootInput.value.value = value === 'wordpress' ? '.' : 'public';
    }
}

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'provisioning') return 'accent';
    if (status === 'pending') return 'warning';
    if (status === 'active') return 'success';
    return 'neutral';
}

function sslStatusVariant(status: string | null): 'neutral' | 'accent' | 'success' | 'warning' {
    if (status === 'issued' || status === 'active') return 'success';
    if (status === 'pending') return 'warning';
    return 'neutral';
}

function formatDate(value: string | null): string {
    if (!value) return '—';
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? value : date.toLocaleDateString();
}

function canIssue(domain: DomainRow): boolean {
    return !domain.ssl_certificate_id || domain.ssl_status === 'failed' || domain.ssl_status === 'revoked';
}

function canRenew(domain: DomainRow): boolean {
    return Boolean(domain.ssl_certificate_id) && domain.ssl_status !== 'failed' && domain.ssl_status !== 'revoked';
}

function documentRootLabel(root: string): string {
    return root === '.' ? t('Project root') : `/${root}`;
}
</script>

<template>
    <PanelLayout :title="t('Websites')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Websites') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Manage websites, domains and web server configuration.') }}
            </p>
        </header>

        <section v-if="canManage" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a website') }}</h2>
            <Form action="/websites" method="post" ref="websiteForm" :on-before="validateWebsite" class="grid gap-4 sm:grid-cols-2" v-slot="{ errors, processing }">
                <div class="space-y-1.5">
                    <label for="name" class="block text-sm font-medium text-zinc-800">{{ t('Name') }}</label>
                    <input
                        id="name"
                        name="name"
                        type="text"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.name" class="text-sm text-red-600">{{ errors.name }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="website_type" class="block text-sm font-medium text-zinc-800">{{
                        t('Website type')
                    }}</label>
                    <select
                        id="website_type"
                        name="website_type"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                        @change="onWebsiteTypeChange"
                    >
                        <option v-for="type in props.websiteTypes" :key="type" :value="type">{{ type }}</option>
                    </select>
                    <p v-if="errors.website_type" class="text-sm text-red-600">{{ errors.website_type }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="document_root" class="block text-sm font-medium text-zinc-800">{{
                        t('Document root')
                    }}</label>
                    <input
                        id="document_root"
                        name="document_root"
                        type="text"
                        ref="documentRootInput"
                        value="public"
                        list="document-root-presets"
                        placeholder="public"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <datalist id="document-root-presets">
                        <option value="public" :label="t('Public folder (Laravel)').toString()" />
                        <option value="public_html" :label="t('Public HTML (WordPress)').toString()" />
                        <option value="." :label="t('Project root (WordPress or static)').toString()" />
                    </datalist>
                    <p class="text-xs text-zinc-500">
                        {{ t('Relative to the project root. Use . to serve files from the project root.') }}
                    </p>
                    <p v-if="errors.document_root" class="text-sm text-red-600">{{ errors.document_root }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="slug" class="block text-sm font-medium text-zinc-800">{{ t('Slug') }}</label>
                    <input
                        id="slug"
                        name="slug"
                        type="text"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.slug" class="text-sm text-red-600">{{ errors.slug }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="php_version" class="block text-sm font-medium text-zinc-800">{{
                        t('PHP version')
                    }}</label>
                    <input
                        id="php_version"
                        name="php_version"
                        type="text"
                        placeholder="8.3"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.php_version" class="text-sm text-red-600">{{ errors.php_version }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="node_id" class="block text-sm font-medium text-zinc-800">{{ t('Server node') }}</label>
                    <select
                        id="node_id"
                        name="node_id"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    >
                        <option value="">{{ t('No node') }}</option>
                        <option v-for="node in props.nodes" :key="node.id" :value="node.id">
                            {{ node.name }} ({{ node.status }})
                        </option>
                    </select>
                    <p v-if="errors.node_id" class="text-sm text-red-600">{{ errors.node_id }}</p>
                </div>
                <div v-if="props.tenants.length > 1" class="space-y-1.5">
                    <label for="tenant_id" class="block text-sm font-medium text-zinc-800">{{ t('Tenant') }}</label>
                    <select
                        id="tenant_id"
                        name="tenant_id"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    >
                        <option v-for="tenant in props.tenants" :key="tenant.id" :value="tenant.id">
                            {{ tenant.name }} ({{ tenant.slug }})
                        </option>
                    </select>
                    <p v-if="errors.tenant_id" class="text-sm text-red-600">{{ errors.tenant_id }}</p>
                </div>
                <div class="space-y-1.5">
                    <label for="upstream_port" class="block text-sm font-medium text-zinc-800">{{
                        t('Upstream port')
                    }}</label>
                    <input
                        id="upstream_port"
                        name="upstream_port"
                        type="number"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.upstream_port" class="text-sm text-red-600">{{ errors.upstream_port }}</p>
                </div>
                <div class="flex items-end sm:col-span-2">
                    <Button type="submit" :disabled="processing">{{ t('Create website') }}</Button>
                </div>
            </Form>
        </section>

        <section v-if="canManage && editingWebsite" class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Edit website') }}: {{ editingWebsite.name }}</h2>
            <Form :action="`/websites/${editingWebsite.id}/update`" method="post" class="grid gap-4 sm:grid-cols-2" v-slot="{ errors, processing }">
                <div class="space-y-1.5">
                    <label :for="`edit-name-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Name') }}</label>
                    <input :id="`edit-name-${editingWebsite.id}`" :value="editingWebsite.name" name="name" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.name" class="text-sm text-red-600">{{ errors.name }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-type-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Website type') }}</label>
                    <select :id="`edit-type-${editingWebsite.id}`" name="website_type" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option v-for="type in props.websiteTypes" :key="type" :value="type" :selected="type === editingWebsite.website_type">{{ type }}</option>
                    </select>
                    <p v-if="errors.website_type" class="text-sm text-red-600">{{ errors.website_type }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-root-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Document root') }}</label>
                    <input :id="`edit-root-${editingWebsite.id}`" :value="editingWebsite.document_root" name="document_root" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.document_root" class="text-sm text-red-600">{{ errors.document_root }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-slug-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Slug') }}</label>
                    <input :id="`edit-slug-${editingWebsite.id}`" :value="editingWebsite.slug" name="slug" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.slug" class="text-sm text-red-600">{{ errors.slug }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-php-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('PHP version') }}</label>
                    <input :id="`edit-php-${editingWebsite.id}`" :value="editingWebsite.php_version ?? ''" name="php_version" type="text" placeholder="8.3" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.php_version" class="text-sm text-red-600">{{ errors.php_version }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-node-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Server node') }}</label>
                    <select :id="`edit-node-${editingWebsite.id}`" name="node_id" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="" :selected="editingWebsite.node_id === null">{{ t('No node') }}</option>
                        <option v-for="node in props.nodes" :key="node.id" :value="node.id" :selected="node.id === editingWebsite.node_id">{{ node.name }} ({{ node.status }})</option>
                    </select>
                    <p v-if="errors.node_id" class="text-sm text-red-600">{{ errors.node_id }}</p>
                </div>
                <div class="space-y-1.5">
                    <label :for="`edit-port-${editingWebsite.id}`" class="block text-sm font-medium text-zinc-800">{{ t('Upstream port') }}</label>
                    <input :id="`edit-port-${editingWebsite.id}`" :value="editingWebsite.upstream_port ?? ''" name="upstream_port" type="number" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    <p v-if="errors.upstream_port" class="text-sm text-red-600">{{ errors.upstream_port }}</p>
                </div>
                <div class="flex items-end sm:col-span-2">
                    <Button type="submit" :disabled="processing">{{ t('Save website') }}</Button>
                </div>
            </Form>
        </section>

        <EmptyState
            v-if="websites.length === 0"
            :title="t('No websites yet')"
            :description="t('Create a website to generate its Nginx and PHP-FPM configuration.')"
        />

        <div v-else class="space-y-5">
            <article
                v-for="website in websites"
                :key="website.id"
                class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs"
            >
                <div class="flex flex-wrap items-start justify-between gap-4 border-b border-zinc-100 p-5">
                    <div>
                        <div class="flex items-center gap-2">
                            <h2 class="text-lg font-semibold">{{ website.name }}</h2>
                            <Badge :variant="statusVariant(website.status)">{{ website.status }}</Badge>
                        </div>
                        <p class="mt-1 text-sm text-zinc-600">
                            {{ website.website_type }} · {{ website.runtime ?? '—' }} ·
                            {{ documentRootLabel(website.document_root) }}
                        </p>
                        <p class="text-xs text-zinc-500">
                            {{ website.slug }}<span v-if="website.primary_domain"> · {{ website.primary_domain }}</span>
                        </p>
                    </div>
                    <div class="flex gap-2">
                        <Link :href="`/websites/${website.id}/files`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('Files') }}
                        </Link>
                        <Link :href="`/websites/${website.id}/backups`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('Backups') }}
                        </Link>
                        <Link :href="`/websites/${website.id}/logs`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('Logs') }}
                        </Link>
                        <Link :href="`/websites/${website.id}/cron`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('Cron') }}
                        </Link>
                        <Link :href="`/websites/${website.id}/releases`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('Releases') }}
                        </Link>
                        <Link :href="`/websites/${website.id}/dns`" class="inline-flex h-9 items-center justify-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 shadow-xs ring-1 ring-zinc-300 ring-inset transition-colors hover:bg-zinc-50">
                            {{ t('DNS') }}
                        </Link>
                        <template v-if="canManage">
                            <Button type="button" variant="secondary" @click="toggleEdit(website.id)">
                                {{ editingId === website.id ? t('Close') : t('Edit') }}
                            </Button>
                            <Form :action="`/websites/${website.id}/sync`" method="post" v-slot="{ processing }">
                                <Button type="submit" variant="secondary" :disabled="processing">{{
                                    t('Regenerate config')
                                }}</Button>
                            </Form>
                            <Form :action="`/websites/${website.id}/delete`" method="post" v-slot="{ processing }">
                                <Button type="submit" variant="ghost" :disabled="processing">{{ t('Delete') }}</Button>
                            </Form>
                        </template>
                    </div>
                </div>

                <div class="grid gap-5 p-5 md:grid-cols-2">
                    <div>
                        <h3 class="mb-2 text-sm font-semibold">{{ t('Domains') }}</h3>
                        <ul v-if="website.domains.length" class="space-y-2">
                            <li
                                v-for="domain in website.domains"
                                :key="domain.id"
                                class="rounded-lg bg-zinc-50 px-3 py-2 text-sm"
                            >
                                <div class="flex flex-wrap items-center justify-between gap-3">
                                    <span
                                        >{{ domain.name }}
                                        <span class="text-xs text-zinc-500">({{ domain.kind }})</span></span
                                    >
                                    <Badge v-if="domain.ssl_status" :variant="sslStatusVariant(domain.ssl_status)">{{
                                        domain.ssl_status
                                    }}</Badge>
                                    <Badge v-else variant="neutral">{{ t('No certificate') }}</Badge>
                                </div>
                                <div class="mt-2 flex flex-wrap items-center justify-between gap-2">
                                    <span class="text-xs text-zinc-500">
                                        <template v-if="domain.ssl_expires_at">
                                            {{ t('Expires') }}: {{ formatDate(domain.ssl_expires_at) }}
                                        </template>
                                        <template v-else>{{ t('SSL is not configured.') }}</template>
                                    </span>
                                    <div v-if="canManage" class="flex flex-wrap items-center gap-1">
                                        <Form
                                            v-if="canIssue(domain)"
                                            :action="`/domains/${domain.id}/ssl/issue`"
                                            method="post"
                                            v-slot="{ processing }"
                                        >
                                            <Button type="submit" variant="secondary" :disabled="processing">{{
                                                t('Issue certificate')
                                            }}</Button>
                                        </Form>
                                        <Form
                                            v-if="canRenew(domain)"
                                            :action="`/ssl-certificates/${domain.ssl_certificate_id}/renew`"
                                            method="post"
                                            v-slot="{ processing }"
                                        >
                                            <Button type="submit" variant="secondary" :disabled="processing">{{
                                                t('Renew certificate')
                                            }}</Button>
                                        </Form>
                                        <Form
                                            :action="`/domains/${domain.id}/delete`"
                                            method="post"
                                            v-slot="{ processing }"
                                        >
                                            <Button type="submit" variant="ghost" :disabled="processing">{{
                                                t('Remove')
                                            }}</Button>
                                        </Form>
                                    </div>
                                </div>
                            </li>
                        </ul>
                        <p v-else class="text-sm text-zinc-500">{{ t('No domains yet.') }}</p>

                        <Form
                            v-if="canManage"
                            :action="`/websites/${website.id}/domains`"
                            method="post"
                            :ref="(el: any) => (domainForms[website.id] = el)"
                            :on-before="() => validateDomain(website.id)"
                            class="mt-3 flex flex-wrap items-end gap-2"
                            v-slot="{ errors, processing }"
                        >
                            <div class="flex-1 space-y-1">
                                <label :for="`domain-${website.id}`" class="block text-xs font-medium text-zinc-600">{{
                                    t('Add domain')
                                }}</label>
                                <input
                                    :id="`domain-${website.id}`"
                                    name="name"
                                    type="text"
                                    placeholder="example.com"
                                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                />
                                <p v-if="errors.name" class="text-sm text-red-600">{{ errors.name }}</p>
                            </div>
                            <select name="kind" class="rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                                <option value="alias">alias</option>
                                <option value="primary">primary</option>
                                <option value="subdomain">subdomain</option>
                            </select>
                            <Button type="submit" variant="secondary" :disabled="processing">{{ t('Add') }}</Button>
                        </Form>
                    </div>
                    <div class="text-sm text-zinc-600">
                        <h3 class="mb-2 text-sm font-semibold text-zinc-900">{{ t('Web server') }}</h3>
                        <p>
                            {{ t('Nginx and PHP-FPM configuration is generated from the website type and runtime.') }}
                        </p>
                        <p v-if="website.php_version" class="mt-1 text-xs">{{ t('PHP') }} {{ website.php_version }}</p>
                        <p v-if="website.upstream_port" class="mt-1 text-xs">
                            {{ t('Upstream port') }} {{ website.upstream_port }}
                        </p>
                    </div>
                </div>

                <div class="border-t border-zinc-100 p-5">
                    <h3 class="mb-2 text-sm font-semibold">{{ t('Resource quotas') }}</h3>
                    <p class="mb-3 text-xs text-zinc-500">
                        {{ t('Limits for databases, processes and cron jobs on this website.') }}
                    </p>
                    <div v-if="canManage">
                        <Form
                            :action="`/websites/${website.id}/quotas`"
                            method="post"
                            class="grid gap-3 sm:grid-cols-4 sm:items-end"
                            v-slot="{ errors, processing }"
                        >
                            <div class="space-y-1">
                                <label :for="`max-databases-${website.id}`" class="block text-xs font-medium text-zinc-600">
                                    {{ t('Databases') }} ({{ website.quota.databases }}/{{ website.quota.max_databases }})
                                </label>
                                <input
                                    :id="`max-databases-${website.id}`"
                                    name="max_databases"
                                    type="number"
                                    min="0"
                                    max="1000"
                                    :value="website.quota.max_databases"
                                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                />
                                <p v-if="errors.max_databases" class="text-xs text-red-600">{{ errors.max_databases }}</p>
                            </div>
                            <div class="space-y-1">
                                <label :for="`max-processes-${website.id}`" class="block text-xs font-medium text-zinc-600">
                                    {{ t('Processes') }} ({{ website.quota.processes }}/{{ website.quota.max_processes }})
                                </label>
                                <input
                                    :id="`max-processes-${website.id}`"
                                    name="max_processes"
                                    type="number"
                                    min="0"
                                    max="1000"
                                    :value="website.quota.max_processes"
                                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                />
                                <p v-if="errors.max_processes" class="text-xs text-red-600">{{ errors.max_processes }}</p>
                            </div>
                            <div class="space-y-1">
                                <label :for="`max-cron-jobs-${website.id}`" class="block text-xs font-medium text-zinc-600">
                                    {{ t('Cron jobs') }} ({{ website.quota.cron_jobs }}/{{ website.quota.max_cron_jobs }})
                                </label>
                                <input
                                    :id="`max-cron-jobs-${website.id}`"
                                    name="max_cron_jobs"
                                    type="number"
                                    min="0"
                                    max="1000"
                                    :value="website.quota.max_cron_jobs"
                                    class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                                />
                                <p v-if="errors.max_cron_jobs" class="text-xs text-red-600">{{ errors.max_cron_jobs }}</p>
                            </div>
                            <div>
                                <Button type="submit" variant="secondary" :disabled="processing">
                                    {{ t('Save quotas') }}
                                </Button>
                            </div>
                        </Form>
                    </div>
                    <div v-else class="flex flex-wrap gap-4 text-xs text-zinc-600">
                        <span>{{ t('Databases') }}: {{ website.quota.databases }}/{{ website.quota.max_databases }}</span>
                        <span>{{ t('Processes') }}: {{ website.quota.processes }}/{{ website.quota.max_processes }}</span>
                        <span>{{ t('Cron jobs') }}: {{ website.quota.cron_jobs }}/{{ website.quota.max_cron_jobs }}</span>
                    </div>
                </div>
            </article>
        </div>
    </PanelLayout>
</template>
