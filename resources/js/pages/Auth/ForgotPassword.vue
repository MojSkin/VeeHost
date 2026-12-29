<script setup lang="ts">
import { Form, Link, usePage } from '@inertiajs/vue3';
import { ref } from 'vue';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';
import type { SharedProps } from '../../types';

const t = useTranslator();
const { status } = usePage<SharedProps>().props;
const forgotForm = ref<any>(null);

function validateForgot() {
    return validateRequired(forgotForm.value, ['email']);
}
</script>

<template>
    <AuthLayout
        :title="t('Forgot your password?')"
        :description="t('Enter your email address and we will send you a link to reset your password.')"
    >
        <div
            v-if="status"
            role="status"
            class="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
        >
            {{ status }}
        </div>

        <Form action="/forgot-password" method="post" ref="forgotForm" :on-before="validateForgot" class="space-y-5" v-slot="{ errors, processing }">
            <Input
                name="email"
                type="email"
                :label="t('Email address')"
                autocomplete="email"
                placeholder="you@example.com"
                autofocus
                :error="errors.email"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Sending...') : t('Send reset link') }}
            </Button>
        </Form>

        <p class="mt-8 text-center text-sm text-zinc-600">
            <Link href="/login" class="font-medium text-indigo-600 hover:text-indigo-500">
                {{ t('Back to sign in') }}
            </Link>
        </p>
    </AuthLayout>
</template>
