<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { reactive, watch } from 'vue';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type MailSettingsRow = {
    from_address: string;
    from_name: string;
    host: string;
    port: number;
    username: string;
    encryption: string;
    has_password: boolean;
    configured: boolean;
};

type EmailTemplateLocaleRow = {
    locale: string;
    locale_name: string;
    subject: string;
    body: string;
    is_custom: boolean;
};

type EmailTemplateRow = {
    key: string;
    label: string;
    default_subject: string;
    default_body: string;
    translations: EmailTemplateLocaleRow[];
};

type EmailLogRow = {
    id: number;
    to_email: string;
    to_name: string | null;
    subject: string;
    status: string;
    error: string | null;
    sent_at: string | null;
    created_at: string;
};

const props = defineProps<{
    mail: MailSettingsRow;
    templates: EmailTemplateRow[];
    emailLogs: EmailLogRow[];
    canManage: boolean;
}>();

type TemplateDraft = { subject: string; body: string };

const sampleValues: Record<string, string> = {
    title: 'Monitoring alert: cpu_percent',
    body: 'CPU usage is 97% on web-1.',
    level: 'critical',
    user_name: 'Alex',
};

const t = useTranslator();
const placeholders = ['{{title}}', '{{body}}', '{{level}}', '{{notification_type}}', '{{user_name}}'];
const drafts = reactive<Record<string, TemplateDraft>>({});

function draftKey(key: string, locale: string): string {
    return `${key}:${locale}`;
}

watch(
    () => props.templates,
    (templates) => {
        for (const key of Object.keys(drafts)) delete drafts[key];
        for (const template of templates) {
            for (const translation of template.translations) {
                drafts[draftKey(template.key, translation.locale)] = {
                    subject: translation.subject,
                    body: translation.body,
                };
            }
        }
    },
    { immediate: true, deep: true },
);

function renderPreview(key: string, text: string): string {
    const values: Record<string, string> = { ...sampleValues, notification_type: key };
    return text.replace(/\{\{\s*([a-z_]+)\s*\}\}/g, (match, name: string) => values[name] ?? match);
}

function statusVariant(status: string): 'neutral' | 'accent' | 'success' | 'warning' | 'danger' {
    if (status === 'sent') return 'success';
    if (status === 'failed') return 'danger';
    if (status === 'queued') return 'warning';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Email')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Email') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Configure SMTP delivery and review every email the panel sends.') }}
            </p>
            <p class="mt-1 text-xs text-zinc-500">
                {{ t('When SMTP is configured, in-app notifications are also sent by email.') }}
            </p>
        </header>

        <div class="mb-8 grid gap-5 lg:grid-cols-3">
            <section v-if="props.canManage" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs lg:col-span-2">
                <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
                    <h2 class="text-base font-semibold">{{ t('SMTP settings') }}</h2>
                    <Badge :variant="props.mail.configured ? 'success' : 'neutral'">
                        {{ props.mail.configured ? t('Configured') : t('Not configured') }}
                    </Badge>
                </div>
                <Form action="/admin/email" method="post" class="grid gap-3 sm:grid-cols-2" v-slot="{ errors, processing }">
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('From address') }}</label>
                        <input :value="props.mail.from_address" name="from_address" type="email" placeholder="noreply@example.com" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.from_address" class="text-xs text-red-600">{{ errors.from_address }}</p>
                    </div>
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('From name') }}</label>
                        <input :value="props.mail.from_name" name="from_name" placeholder="VeeHost" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.from_name" class="text-xs text-red-600">{{ errors.from_name }}</p>
                    </div>
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('SMTP host') }}</label>
                        <input :value="props.mail.host" name="host" placeholder="smtp.example.com" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.host" class="text-xs text-red-600">{{ errors.host }}</p>
                    </div>
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('SMTP port') }}</label>
                        <input :value="props.mail.port" name="port" type="number" min="1" max="65535" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.port" class="text-xs text-red-600">{{ errors.port }}</p>
                    </div>
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('Encryption') }}</label>
                        <select name="encryption" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                            <option value="none" :selected="props.mail.encryption === 'none'">none</option>
                            <option value="starttls" :selected="props.mail.encryption === 'starttls'">starttls</option>
                            <option value="tls" :selected="props.mail.encryption === 'tls'">tls</option>
                        </select>
                        <p v-if="errors.encryption" class="text-xs text-red-600">{{ errors.encryption }}</p>
                    </div>
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('SMTP username') }}</label>
                        <input :value="props.mail.username" name="username" autocomplete="off" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.username" class="text-xs text-red-600">{{ errors.username }}</p>
                    </div>
                    <div class="space-y-1 sm:col-span-2">
                        <label class="block text-xs font-medium text-zinc-600">
                            {{ props.mail.has_password ? t('New SMTP password (leave blank to keep the current one)') : t('SMTP password') }}
                        </label>
                        <input name="password" type="password" autocomplete="new-password" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.password" class="text-xs text-red-600">{{ errors.password }}</p>
                    </div>
                    <div class="sm:col-span-2">
                        <Button type="submit" :disabled="processing">{{ t('Save email settings') }}</Button>
                    </div>
                </Form>
            </section>

            <section v-if="props.canManage" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                <h2 class="mb-4 text-base font-semibold">{{ t('Send a test email') }}</h2>
                <Form action="/admin/email/test" method="post" class="space-y-3" v-slot="{ errors, processing }">
                    <div class="space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('Recipient') }}</label>
                        <input name="to_email" type="email" placeholder="you@example.com" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                        <p v-if="errors.to_email" class="text-xs text-red-600">{{ errors.to_email }}</p>
                    </div>
                    <Button type="submit" variant="secondary" :disabled="processing || !props.mail.configured">
                        {{ t('Send test email') }}
                    </Button>
                    <p v-if="!props.mail.configured" class="text-xs text-zinc-500">
                        {{ t('Save the SMTP settings first.') }}
                    </p>
                </Form>
            </section>
        </div>

        <section class="mb-8">
            <h2 class="text-base font-semibold">{{ t('Notification email templates') }}</h2>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Edit the subject and body for each notification type and language. Emails use the language of the recipient. Placeholders:') }}
                <code v-for="placeholder in placeholders" :key="placeholder" class="me-1 font-mono text-xs">{{ placeholder }}</code>
            </p>
            <div v-if="props.canManage" class="mt-4 space-y-5">
                <article v-for="template in props.templates" :key="template.key" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
                    <h3 class="text-base font-semibold text-zinc-900">{{ t(template.label) }}</h3>
                    <div class="mt-4 grid gap-4 xl:grid-cols-2">
                        <section
                            v-for="translation in template.translations"
                            :key="translation.locale"
                            class="rounded-lg border border-zinc-200 p-4"
                        >
                            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                                <h4 class="text-sm font-semibold text-zinc-900">
                                    {{ translation.locale_name }}
                                    <span class="ms-1 font-mono text-xs font-normal text-zinc-500">{{ translation.locale }}</span>
                                </h4>
                                <Badge :variant="translation.is_custom ? 'accent' : 'neutral'">
                                    {{ translation.is_custom ? t('Custom') : t('Default') }}
                                </Badge>
                            </div>
                            <Form :action="`/admin/email/templates/${template.key}`" method="post" class="space-y-3" v-slot="{ errors, processing }">
                                <input type="hidden" name="locale" :value="translation.locale" />
                                <div class="space-y-1">
                                    <label class="block text-xs font-medium text-zinc-600">{{ t('Subject') }}</label>
                                    <input v-model="drafts[draftKey(template.key, translation.locale)].subject" name="subject" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                                    <p v-if="errors.subject" class="text-xs text-red-600">{{ errors.subject }}</p>
                                </div>
                                <div class="space-y-1">
                                    <label class="block text-xs font-medium text-zinc-600">{{ t('Body') }}</label>
                                    <textarea v-model="drafts[draftKey(template.key, translation.locale)].body" name="body" rows="4" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 font-mono text-xs"></textarea>
                                    <p v-if="errors.body" class="text-xs text-red-600">{{ errors.body }}</p>
                                </div>
                                <p v-if="errors.locale" class="text-xs text-red-600">{{ errors.locale }}</p>
                                <div class="rounded-lg border border-zinc-200 bg-zinc-50 p-3">
                                    <p class="mb-1 text-xs font-semibold text-zinc-700">{{ t('Preview with sample values') }}</p>
                                    <p class="mb-2 text-xs text-zinc-500">
                                        {{ t('Title:') }} {{ sampleValues.title }} · {{ t('Body:') }} {{ sampleValues.body }} ·
                                        {{ t('Level:') }} {{ sampleValues.level }} · {{ t('User:') }} {{ sampleValues.user_name }} ·
                                        {{ t('Type:') }} {{ template.key }}
                                    </p>
                                    <p class="text-xs text-zinc-500">{{ t('Subject') }}</p>
                                    <p class="text-sm font-medium break-words text-zinc-900">
                                        {{ renderPreview(template.key, drafts[draftKey(template.key, translation.locale)].subject) }}
                                    </p>
                                    <p class="mt-2 text-xs text-zinc-500">{{ t('Body') }}</p>
                                    <p class="text-sm break-words whitespace-pre-wrap text-zinc-900">
                                        {{ renderPreview(template.key, drafts[draftKey(template.key, translation.locale)].body) }}
                                    </p>
                                </div>
                                <div class="flex flex-wrap items-center gap-2">
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save template') }}</Button>
                                </div>
                            </Form>
                            <Form
                                v-if="translation.is_custom"
                                :action="`/admin/email/templates/${template.key}/reset`"
                                method="post"
                                class="mt-2"
                                v-slot="{ processing: resetting }"
                            >
                                <input type="hidden" name="locale" :value="translation.locale" />
                                <Button type="submit" variant="ghost" :disabled="resetting">{{ t('Reset to default') }}</Button>
                            </Form>
                        </section>
                    </div>
                </article>
            </div>
        </section>

        <h2 class="mb-3 text-base font-semibold">{{ t('Recent emails') }}</h2>
        <EmptyState
            v-if="props.emailLogs.length === 0"
            :title="t('No emails yet')"
            :description="t('Test emails and notification emails will appear here.')"
        />
        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Recipient') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Subject') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Time') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="log in props.emailLogs" :key="log.id">
                            <td class="px-6 py-4">
                                <span class="font-medium">{{ log.to_email }}</span>
                                <span v-if="log.to_name" class="block text-xs text-zinc-500">{{ log.to_name }}</span>
                            </td>
                            <td class="max-w-xs px-6 py-4">
                                <span>{{ log.subject }}</span>
                                <span v-if="log.error" class="mt-1 block text-xs break-words text-red-600">{{ log.error }}</span>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="statusVariant(log.status)">{{ log.status }}</Badge>
                            </td>
                            <td class="px-6 py-4 text-xs whitespace-nowrap text-zinc-500">
                                {{ log.sent_at ?? log.created_at }}
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Form
                                    v-if="props.canManage && log.status !== 'sent'"
                                    :action="`/admin/email/logs/${log.id}/retry`"
                                    method="post"
                                    v-slot="{ processing }"
                                >
                                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Retry') }}</Button>
                                </Form>
                                <span v-else-if="log.status === 'sent'" class="text-xs text-zinc-500">{{ t('Sent') }}</span>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
