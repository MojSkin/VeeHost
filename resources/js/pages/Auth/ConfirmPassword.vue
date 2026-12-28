<script setup lang="ts">
import { Form } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';

const t = useTranslator();
</script>

<template>
    <AuthLayout
        :title="t('Confirm your password')"
        :description="t('This is a secure area. Confirm your password before you continue.')"
    >
        <Form action="/confirm-password" method="post" class="space-y-5" v-slot="{ errors, processing }">
            <Input
                name="password"
                type="password"
                :label="t('Password')"
                autocomplete="current-password"
                required
                autofocus
                :error="errors.password"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Confirming...') : t('Confirm') }}
            </Button>
        </Form>
    </AuthLayout>
</template>
