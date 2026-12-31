<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type NotificationRow = {
    id: number;
    notification_type: string;
    title: string;
    body: string;
    level: string;
    action_url: string | null;
    read_at: string | null;
    created_at: string;
};

type PreferenceRow = {
    key: string;
    label: string;
    email_enabled: boolean;
};

const props = defineProps<{
    notifications: NotificationRow[];
    unreadCount: number;
    emailPreferences: PreferenceRow[];
    emailConfigured: boolean;
}>();
const t = useTranslator();

function levelVariant(level: string): 'neutral' | 'accent' | 'success' | 'warning' | 'danger' {
    if (level === 'critical') return 'danger';
    if (level === 'warning') return 'warning';
    if (level === 'success') return 'success';
    if (level === 'info') return 'accent';
    return 'neutral';
}
</script>

<template>
    <PanelLayout :title="t('Notifications')">
        <header class="mb-6 flex flex-wrap items-end justify-between gap-3">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">{{ t('Notifications') }}</h1>
                <p class="mt-1 text-sm text-zinc-600">{{ t('Alerts, billing events and system messages for your account.') }}</p>
            </div>
            <div class="flex items-center gap-3">
                <span class="text-sm text-zinc-600">{{ t('Unread') }}: {{ props.unreadCount }}</span>
                <Form v-if="props.unreadCount > 0" action="/notifications/read-all" method="post" v-slot="{ processing }">
                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Mark all as read') }}</Button>
                </Form>
            </div>
        </header>

        <section class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="text-base font-semibold">{{ t('Email notifications') }}</h2>
            <p class="mt-1 text-sm text-zinc-600">
                {{ t('Choose which notification types are also sent to your email address.') }}
            </p>
            <p v-if="!props.emailConfigured" class="mt-1 text-xs text-amber-700">
                {{ t('SMTP email delivery is not configured by the administrator yet.') }}
            </p>
            <Form action="/notifications/preferences" method="post" class="mt-4 flex flex-wrap items-end gap-4" v-slot="{ processing }">
                <label v-for="preference in props.emailPreferences" :key="preference.key" class="flex items-center gap-2 text-sm text-zinc-700">
                    <input
                        type="checkbox"
                        :name="preference.key"
                        value="1"
                        :checked="preference.email_enabled"
                        class="size-4 rounded border-zinc-300 text-indigo-600"
                    />
                    <span>{{ t(preference.label) }}</span>
                </label>
                <Button type="submit" variant="secondary" :disabled="processing">{{ t('Save preferences') }}</Button>
            </Form>
        </section>

        <EmptyState
            v-if="props.notifications.length === 0"
            :title="t('No notifications yet')"
            :description="t('Alerts and billing events will appear here.')"
        />

        <section v-else class="space-y-3">
            <article
                v-for="notification in props.notifications"
                :key="notification.id"
                class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs"
                :class="notification.read_at ? '' : 'border-indigo-200 bg-indigo-50/30'"
            >
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div class="min-w-0">
                        <div class="flex flex-wrap items-center gap-2">
                            <h2 class="text-base font-semibold text-zinc-900">{{ notification.title }}</h2>
                            <Badge :variant="levelVariant(notification.level)">{{ notification.level }}</Badge>
                            <Badge v-if="!notification.read_at" variant="accent">{{ t('Unread') }}</Badge>
                        </div>
                        <p class="mt-1 text-sm text-zinc-600">{{ notification.body }}</p>
                        <p class="mt-2 text-xs text-zinc-500">{{ notification.created_at }}</p>
                    </div>
                    <div class="flex shrink-0 flex-wrap gap-2">
                        <Link
                            v-if="notification.action_url"
                            :href="notification.action_url"
                            class="inline-flex h-9 items-center rounded-lg bg-white px-3 text-sm font-medium text-zinc-900 ring-1 ring-zinc-300 ring-inset hover:bg-zinc-50"
                        >
                            {{ t('Open') }}
                        </Link>
                        <Form
                            v-if="!notification.read_at"
                            :action="`/notifications/${notification.id}/read`"
                            method="post"
                            v-slot="{ processing }"
                        >
                            <Button type="submit" variant="secondary" :disabled="processing">{{ t('Mark as read') }}</Button>
                        </Form>
                    </div>
                </div>
            </article>
        </section>
    </PanelLayout>
</template>
