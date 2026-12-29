<script setup lang="ts">
import { Form, Link, usePage } from '@inertiajs/vue3';
import { ref } from 'vue';

import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';
import type { SharedProps } from '../../types';

const t = useTranslator();
const { status } = usePage<SharedProps>().props;
const loginForm = ref<any>(null);

function validateLogin() {
    return validateRequired(loginForm.value, ['email', 'password']);
}
</script>

<template>
    <AuthLayout :title="t('Sign in to your account')" :description="t('Welcome back. Enter your details to continue.')">
        <div
            v-if="status"
            role="status"
            class="mb-6 rounded-lg border border-emerald-400/30 bg-emerald-400/10 px-4 py-3 text-sm text-emerald-300"
        >
            {{ status }}
        </div>

        <Form
            action="/login"
            method="post"
            :reset-on-success="['password']"
            ref="loginForm"
            :on-before="validateLogin"
            class="space-y-5"
            v-slot="{ errors, processing }"
        >
            <div class="space-y-1.5">
                <label for="email" class="block text-sm font-medium text-[#eff6f2]">{{ t('Email address') }}</label>
                <input
                    id="email"
                    name="email"
                    type="email"
                    autocomplete="email"
                    placeholder="you@example.com"
                    autofocus
                    class="block w-full rounded-lg border border-[#2c4549] bg-[#192b31] px-3 py-2 text-sm text-[#eff6f2] placeholder:text-[#687d79] focus:outline-none focus:ring-2 focus:ring-[#5ed6c0] focus:ring-inset"
                />
                <p v-if="errors.email" class="text-sm text-red-400">{{ errors.email }}</p>
            </div>

            <div class="space-y-1.5">
                <label for="password" class="block text-sm font-medium text-[#eff6f2]">{{ t('Password') }}</label>
                <input
                    id="password"
                    name="password"
                    type="password"
                    autocomplete="current-password"
                    class="block w-full rounded-lg border border-[#2c4549] bg-[#192b31] px-3 py-2 text-sm text-[#eff6f2] placeholder:text-[#687d79] focus:outline-none focus:ring-2 focus:ring-[#5ed6c0] focus:ring-inset"
                />
                <p v-if="errors.password" class="text-sm text-red-400">{{ errors.password }}</p>
            </div>

            <div class="flex items-center justify-between gap-4">
                <label class="flex items-center gap-2 text-sm text-[#9eb1ad]">
                    <input
                        type="checkbox"
                        name="remember"
                        value="1"
                        class="size-4 rounded border-[#2c4549] bg-[#192b31] text-[#5ed6c0] focus:ring-[#5ed6c0]"
                    />
                    {{ t('Remember me') }}
                </label>
                <Link href="/forgot-password" class="text-sm font-medium text-[#5ed6c0] hover:text-[#8ee8d6]">
                    {{ t('Forgot password?') }}
                </Link>
            </div>

            <button
                type="submit"
                :disabled="processing"
                class="inline-flex h-10 w-full items-center justify-center rounded-lg bg-[#5ed6c0] px-4 text-sm font-bold text-[#102522] transition-colors hover:bg-[#4cc4ae] disabled:cursor-not-allowed disabled:opacity-60"
            >
                {{ processing ? t('Signing in...') : t('Sign in') }}
            </button>
        </Form>

        <p class="mt-8 text-center text-sm text-[#9eb1ad]">
            {{ t("Don't have an account?") }}
            <Link href="/register" class="font-medium text-[#5ed6c0] hover:text-[#8ee8d6]">
                {{ t('Create an account') }}
            </Link>
        </p>
    </AuthLayout>
</template>
