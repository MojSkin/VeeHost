<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { ref } from 'vue';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';

const t = useTranslator();
const recovery = ref(false);
const twoFactorForm = ref<any>(null);

function validateTwoFactor() {
    return validateRequired(twoFactorForm.value, ['code']);
}
</script>

<template>
    <AuthLayout
        :title="t('Two-factor authentication')"
        :description="
            recovery
                ? t('Enter one of the recovery codes you saved when you enabled two-factor authentication.')
                : t('Enter the six-digit code from your authenticator app.')
        "
    >
        <Form action="/two-factor-challenge" method="post" ref="twoFactorForm" :on-before="validateTwoFactor" class="space-y-5" v-slot="{ errors, processing }">
            <Input
                name="code"
                type="text"
                :inputmode="recovery ? 'text' : 'numeric'"
                autocomplete="one-time-code"
                :label="recovery ? t('Recovery code') : t('Authentication code')"
                autofocus
                :error="errors.code"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Verifying...') : t('Verify') }}
            </Button>
            <button
                type="button"
                class="w-full text-center text-sm font-medium text-indigo-600 hover:text-indigo-500"
                @click="recovery = !recovery"
            >
                {{ recovery ? t('Use an authenticator code') : t('Use a recovery code') }}
            </button>
        </Form>

        <p class="mt-8 text-center text-sm text-zinc-600">
            <Link href="/login" class="font-medium text-indigo-600 hover:text-indigo-500">
                {{ t('Back to sign in') }}
            </Link>
        </p>
    </AuthLayout>
</template>
