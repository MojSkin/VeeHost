<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { ref } from 'vue';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';

const t = useTranslator();
const confirmForm = ref<any>(null);

function validateConfirm() {
    return validateRequired(confirmForm.value, ['password']);
}
</script>

<template>
    <AuthLayout
        :title="t('Confirm your password')"
        :description="t('This is a secure area. Confirm your password before you continue.')"
    >
        <Form action="/confirm-password" method="post" ref="confirmForm" :on-before="validateConfirm" class="space-y-5" v-slot="{ errors, processing }">
            <Input
                name="password"
                type="password"
                :label="t('Password')"
                autocomplete="current-password"
                autofocus
                :error="errors.password"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Confirming...') : t('Confirm') }}
            </Button>
        </Form>
    </AuthLayout>
</template>
