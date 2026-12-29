<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { ref } from 'vue';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type TenantUserRow = { id: number; name: string; email: string };
type TenantRow = { id: number; name: string; slug: string; status: string; users: TenantUserRow[] };

const props = defineProps<{ tenants: TenantRow[] }>();
const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('Tenants')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Tenants') }}</h1>
        </header>

        <div class="space-y-5">
            <article
                v-for="tenant in props.tenants"
                :key="tenant.id"
                class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs"
            >
                <div class="flex items-center justify-between">
                    <div>
                        <h2 class="text-lg font-semibold">{{ tenant.name }}</h2>
                        <p class="text-xs text-zinc-500">{{ tenant.slug }} · {{ tenant.status }}</p>
                    </div>
                </div>

                <ul class="mt-4 space-y-2">
                    <li
                        v-for="member in tenant.users"
                        :key="member.id"
                        class="flex items-center justify-between rounded-lg bg-zinc-50 px-3 py-2 text-sm"
                    >
                        <span>{{ member.name }} <span class="text-xs text-zinc-500">({{ member.email }})</span></span>
                        <Form :action="`/admin/tenants/${tenant.id}/users/${member.id}/delete`" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="ghost" :disabled="processing">{{ t('Remove') }}</Button>
                        </Form>
                    </li>
                    <li v-if="tenant.users.length === 0" class="text-sm text-zinc-500">{{ t('No members yet.') }}</li>
                </ul>

                <Form
                    :action="`/admin/tenants/${tenant.id}/users`"
                    method="post"
                    class="mt-4 flex items-end gap-2"
                    v-slot="{ processing }"
                >
                    <div class="flex-1 space-y-1">
                        <label class="block text-xs font-medium text-zinc-600">{{ t('Email or name') }}</label>
                        <input name="identifier" type="text" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm" />
                    </div>
                    <Button type="submit" variant="secondary" :disabled="processing">{{ t('Add member') }}</Button>
                </Form>
            </article>
        </div>
    </PanelLayout>
</template>
EOF
echo done