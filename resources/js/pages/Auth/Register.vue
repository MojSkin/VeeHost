<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';

const t = useTranslator();
</script>

<template>
    <AuthLayout :title="t('Create your account')" :description="t('Start managing your hosting with VeeHost.')">
        <Form
            action="/register"
            method="post"
            :reset-on-success="['password', 'password_confirmation']"
            class="space-y-5"
            v-slot="{ errors, processing }"
        >
            <Input
                name="name"
                type="text"
                :label="t('Full name')"
                autocomplete="name"
                required
                autofocus
                :error="errors.name"
            />
            <Input
                name="email"
                type="email"
                :label="t('Email address')"
                autocomplete="email"
                placeholder="you@example.com"
                required
                :error="errors.email"
            />
            <Input
                name="password"
                type="password"
                :label="t('Password')"
                autocomplete="new-password"
                required
                :hint="t('Use at least 8 characters.')"
                :error="errors.password"
            />
            <Input
                name="password_confirmation"
                type="password"
                :label="t('Confirm password')"
                autocomplete="new-password"
                required
                :error="errors.password_confirmation"
            />
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Creating account...') : t('Create account') }}
            </Button>
        </Form>

        <p class="mt-8 text-center text-sm text-zinc-600">
            {{ t('Already have an account?') }}
            <Link href="/login" class="font-medium text-indigo-600 hover:text-indigo-500">
                {{ t('Sign in') }}
            </Link>
        </p>
    </AuthLayout>
</template>
