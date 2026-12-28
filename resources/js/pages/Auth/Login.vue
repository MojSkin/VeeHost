<script setup lang="ts">
import { Form, Link, usePage } from '@inertiajs/vue3';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import type { SharedProps } from '../../types';

const t = useTranslator();
const { status } = usePage<SharedProps>().props;
</script>

<template>
    <AuthLayout :title="t('Sign in to your account')" :description="t('Welcome back. Enter your details to continue.')">
        <div
            v-if="status"
            role="status"
            class="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
        >
            {{ status }}
        </div>

        <Form
            action="/login"
            method="post"
            :reset-on-success="['password']"
            class="space-y-5"
            v-slot="{ errors, processing }"
        >
            <Input
                name="email"
                type="email"
                :label="t('Email address')"
                autocomplete="email"
                placeholder="you@example.com"
                required
                autofocus
                :error="errors.email"
            />
            <Input
                name="password"
                type="password"
                :label="t('Password')"
                autocomplete="current-password"
                required
                :error="errors.password"
            />
            <div class="flex items-center justify-between gap-4">
                <label class="flex items-center gap-2 text-sm text-zinc-600">
                    <input
                        type="checkbox"
                        name="remember"
                        value="1"
                        class="size-4 rounded border-zinc-300 text-indigo-600 focus:ring-indigo-600"
                    />
                    {{ t('Remember me') }}
                </label>
                <Link href="/forgot-password" class="text-sm font-medium text-indigo-600 hover:text-indigo-500">
                    {{ t('Forgot password?') }}
                </Link>
            </div>
            <Button type="submit" class="w-full" :disabled="processing">
                {{ processing ? t('Signing in...') : t('Sign in') }}
            </Button>
        </Form>

        <p class="mt-8 text-center text-sm text-zinc-600">
            {{ t("Don't have an account?") }}
            <Link href="/register" class="font-medium text-indigo-600 hover:text-indigo-500">
                {{ t('Create an account') }}
            </Link>
        </p>
    </AuthLayout>
</template>
