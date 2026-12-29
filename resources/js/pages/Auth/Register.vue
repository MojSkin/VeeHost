<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { ref } from 'vue';

import AuthLayout from '../../layouts/AuthLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';

const t = useTranslator();
const registerForm = ref<any>(null);

function validateRegister() {
    return validateRequired(registerForm.value, ['name', 'email', 'password', 'password_confirmation']);
}
</script>

<template>
    <AuthLayout :title="t('Create your account')" :description="t('Start managing your hosting with VeeHost.')">
        <Form
            action="/register"
            method="post"
            :reset-on-success="['password', 'password_confirmation']"
            ref="registerForm"
            :on-before="validateRegister"
            class="space-y-5"
            v-slot="{ errors, processing }"
        >
            <div class="space-y-1.5">
                <label for="name" class="block text-sm font-medium text-[#eff6f2]">{{ t('Full name') }}</label>
                <input
                    id="name"
                    name="name"
                    type="text"
                    autocomplete="name"
                    autofocus
                    class="block w-full rounded-lg border border-[#2c4549] bg-[#192b31] px-3 py-2 text-sm text-[#eff6f2] placeholder:text-[#687d79] focus:outline-none focus:ring-2 focus:ring-[#5ed6c0] focus:ring-inset"
                />
                <p v-if="errors.name" class="text-sm text-red-400">{{ errors.name }}</p>
            </div>

            <div class="space-y-1.5">
                <label for="email" class="block text-sm font-medium text-[#eff6f2]">{{ t('Email address') }}</label>
                <input
                    id="email"
                    name="email"
                    type="email"
                    autocomplete="email"
                    placeholder="you@example.com"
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
                    autocomplete="new-password"
                    class="block w-full rounded-lg border border-[#2c4549] bg-[#192b31] px-3 py-2 text-sm text-[#eff6f2] placeholder:text-[#687d79] focus:outline-none focus:ring-2 focus:ring-[#5ed6c0] focus:ring-inset"
                />
                <p class="text-sm text-[#687d79]">{{ t('Use at least 8 characters.') }}</p>
                <p v-if="errors.password" class="text-sm text-red-400">{{ errors.password }}</p>
            </div>

            <div class="space-y-1.5">
                <label for="password_confirmation" class="block text-sm font-medium text-[#eff6f2]">{{
                    t('Confirm password')
                }}</label>
                <input
                    id="password_confirmation"
                    name="password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    class="block w-full rounded-lg border border-[#2c4549] bg-[#192b31] px-3 py-2 text-sm text-[#eff6f2] placeholder:text-[#687d79] focus:outline-none focus:ring-2 focus:ring-[#5ed6c0] focus:ring-inset"
                />
                <p v-if="errors.password_confirmation" class="text-sm text-red-400">
                    {{ errors.password_confirmation }}
                </p>
            </div>

            <button
                type="submit"
                :disabled="processing"
                class="inline-flex h-10 w-full items-center justify-center rounded-lg bg-[#5ed6c0] px-4 text-sm font-bold text-[#102522] transition-colors hover:bg-[#4cc4ae] disabled:cursor-not-allowed disabled:opacity-60"
            >
                {{ processing ? t('Creating account...') : t('Create account') }}
            </button>
        </Form>

        <p class="mt-8 text-center text-sm text-[#9eb1ad]">
            {{ t('Already have an account?') }}
            <Link href="/login" class="font-medium text-[#5ed6c0] hover:text-[#8ee8d6]">
                {{ t('Sign in') }}
            </Link>
        </p>
    </AuthLayout>
</template>
