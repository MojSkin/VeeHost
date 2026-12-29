<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Badge from '../../components/ui/Badge.vue';
import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

type TokenRow = {
    id: number;
    name: string;
    scopes: string[];
    last_used_at: string | null;
    expires_at: string | null;
    revoked: boolean;
    created_at: string;
};

const props = defineProps<{ tokens: TokenRow[]; availableScopes: string[] }>();
const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('API tokens')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('API tokens') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Create scoped personal tokens for the public API.') }}</p>
        </header>

        <section class="mb-8 rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Create a token') }}</h2>
            <Form action="/settings/tokens" method="post" class="space-y-4" v-slot="{ errors, processing }">
                <Input name="name" :label="t('Token name')" placeholder="deploy-script" :error="errors.name" />
                <div class="flex flex-wrap gap-4">
                    <label v-for="scope in props.availableScopes" :key="scope" class="flex items-center gap-2 text-sm">
                        <input type="checkbox" name="scopes[]" :value="scope" :checked="scope === 'websites.read'" />
                        <span class="font-mono text-xs">{{ scope }}</span>
                    </label>
                </div>
                <p v-if="errors.scopes" class="text-xs text-red-600">{{ errors.scopes }}</p>
                <Button type="submit" :disabled="processing">{{ t('Create token') }}</Button>
            </Form>
        </section>

        <section class="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-zinc-200 text-start text-sm">
                    <thead class="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                        <tr>
                            <th class="px-6 py-3 text-start">{{ t('Name') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Scopes') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Last used') }}</th>
                            <th class="px-6 py-3 text-start">{{ t('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-100">
                        <tr v-for="token in props.tokens" :key="token.id">
                            <td class="px-6 py-4">
                                <p class="font-medium">{{ token.name }}</p>
                                <p class="text-xs text-zinc-500">{{ token.created_at }}</p>
                            </td>
                            <td class="px-6 py-4 font-mono text-xs">{{ token.scopes.join(', ') }}</td>
                            <td class="px-6 py-4 text-xs text-zinc-500">{{ token.last_used_at || '—' }}</td>
                            <td class="px-6 py-4 whitespace-nowrap">
                                <Badge v-if="token.revoked" variant="neutral">{{ t('Revoked') }}</Badge>
                                <Form v-else :action="`/settings/tokens/${token.id}/revoke`" method="post" v-slot="{ processing }">
                                    <Button type="submit" variant="ghost" :disabled="processing">{{ t('Revoke') }}</Button>
                                </Form>
                            </td>
                        </tr>
                        <tr v-if="props.tokens.length === 0">
                            <td colspan="4" class="px-6 py-6 text-center text-sm text-zinc-500">{{ t('No API tokens yet.') }}</td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </section>
    </PanelLayout>
</template>
