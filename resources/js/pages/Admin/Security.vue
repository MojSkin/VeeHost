<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';

const props = defineProps<{
    policy: { min_length: number; require_letter: boolean; require_number: boolean };
    canManage: boolean;
}>();

const t = useTranslator();
</script>

<template>
    <PanelLayout :title="t('Security policy')">
        <header class="mb-6">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Security policy') }}</h1>
            <p class="mt-1 text-sm text-zinc-600">{{ t('Set the password rules for every account.') }}</p>
        </header>

        <section v-if="props.canManage" class="rounded-xl border border-zinc-200 bg-white p-5 shadow-xs">
            <h2 class="mb-4 text-base font-semibold">{{ t('Password policy') }}</h2>
            <Form action="/admin/security" method="post" class="grid gap-4 sm:grid-cols-3" v-slot="{ errors, processing }">
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Minimum length') }}</label>
                    <input
                        name="min_length"
                        type="number"
                        min="8"
                        max="128"
                        :value="props.policy.min_length"
                        class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm"
                    />
                    <p v-if="errors.min_length" class="text-xs text-red-600">{{ errors.min_length }}</p>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Require a letter') }}</label>
                    <select name="require_letter" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="1" :selected="props.policy.require_letter">{{ t('Yes') }}</option>
                        <option value="0" :selected="!props.policy.require_letter">{{ t('No') }}</option>
                    </select>
                </div>
                <div class="space-y-1">
                    <label class="block text-xs font-medium text-zinc-600">{{ t('Require a number') }}</label>
                    <select name="require_number" class="block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm">
                        <option value="1" :selected="props.policy.require_number">{{ t('Yes') }}</option>
                        <option value="0" :selected="!props.policy.require_number">{{ t('No') }}</option>
                    </select>
                </div>
                <div class="sm:col-span-3">
                    <Button type="submit" :disabled="processing">{{ t('Save policy') }}</Button>
                </div>
            </Form>
        </section>
    </PanelLayout>
</template>
