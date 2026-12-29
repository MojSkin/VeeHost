<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import Input from '../../components/ui/Input.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type CronJobRow = {
    id: number;
    schedule: string;
    command: string;
    enabled: boolean;
    last_run_at: string | null;
    last_status: string | null;
};

const props = defineProps<{ website: number; jobs: CronJobRow[] }>();

const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('Cron jobs')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Cron jobs') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Scheduled commands for this website.') }}</p>
        </header>

        <section class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Add a cron job') }}</h2>
            <Form
                :action="`/websites/${props.website}/cron`"
                method="post"
                class="grid gap-4 sm:grid-cols-2"
                v-slot="{ errors, processing }"
            >
                <div>
                    <Input name="schedule" :label="t('Schedule')" placeholder="* * * * *" required />
                    <p v-if="errors.schedule" class="mt-1 text-xs text-red-600">{{ errors.schedule }}</p>
                </div>
                <div>
                    <Input name="command" :label="t('Command')" placeholder="php artisan schedule:run" required />
                    <p v-if="errors.command" class="mt-1 text-xs text-red-600">{{ errors.command }}</p>
                </div>
                <div class="sm:col-span-2">
                    <Button type="submit" :disabled="processing">{{ t('Add cron job') }}</Button>
                </div>
            </Form>
        </section>

        <EmptyState
            v-if="jobs.length === 0"
            :title="t('No cron jobs yet')"
            :description="t('Add a schedule and command to run work on this website.')"
        />

        <section v-else class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Schedule') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Command') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Status') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="job in jobs" :key="job.id">
                            <td class="px-6 py-4 font-mono text-xs whitespace-nowrap">{{ job.schedule }}</td>
                            <td class="px-6 py-4 font-mono text-xs">{{ job.command }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge :variant="job.enabled ? 'success' : 'neutral'">
                                    {{ job.enabled ? t('Enabled') : t('Disabled') }}
                                </Badge>
                            </td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <div class="flex gap-2">
                                    <Form :action="`/cron-jobs/${job.id}/toggle`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="secondary" :disabled="processing">
                                            {{ job.enabled ? t('Disable') : t('Enable') }}
                                        </Button>
                                    </Form>
                                    <Form :action="`/cron-jobs/${job.id}/delete`" method="post" v-slot="{ processing }">
                                        <Button type="submit" variant="ghost" :disabled="processing">
                                            {{ t('Delete') }}
                                        </Button>
                                    </Form>
                                </div>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
