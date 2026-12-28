<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';

defineProps<{
    token: string;
    email: string;
}>();

const t = useTranslator();
</script>

<template>
    <AuthLayout :title="t('Reset your password')" :description="t('Choose a new password for your account.')">
        <Form action="/reset-password" method="post" class="space-y-5" v-slot="{ errors, processing }">
            <input type="hidden" name="token" :value="token" />
            <Input
                name="email"
                type="email"
                :label="t('Email address')"
                autocomplete="username"
                :default-value="email"
                readonly
                :error="errors.email"
            />
            <Input
                name="password"
                type="password"
                :label="t('New password')"
                autocomplete="new-password"
                required
                autofocus
                :error="errors.password"
            />
            <Input
                name="password_confirmation"
                type="password"
                :label="t('Confirm new password')"
                autocomplete="new-password"
                required
                :error="errors.password_confirmation"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Saving...') : t('Reset password') }}
            </Button>
        </Form>
    </AuthLayout>
</template>
