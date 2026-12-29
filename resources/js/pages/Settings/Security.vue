<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { ref } from 'vue';

import Button from '../../components/ui/Button.vue';
import Input from '../../components/ui/Input.vue';
import PanelLayout from '../../layouts/PanelLayout.vue';
import { useTranslator } from '../../lib/i18n';
import { validateRequired } from '../../lib/validation';

type Setup = {
    qrCode: string;
    key: string;
};

defineProps<{
    twoFactorEnabled: boolean;
    setup: Setup | null;
    recoveryCodes: string[] | null;
}>();

const t = useTranslator();
const confirmForm = ref<any>(null);
const passwordForm = ref<any>(null);
const otherDevicesForm = ref<any>(null);

function validateConfirm() {
    return validateRequired(confirmForm.value, ['code']);
}
function validatePassword() {
    return validateRequired(passwordForm.value, ['current_password', 'password', 'password_confirmation']);
}
function validateOtherDevices() {
    return validateRequired(otherDevicesForm.value, ['password']);
}
</script>

<template>
    <PanelLayout :title="t('Security')">
        <header class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight">{{ t('Security') }}</h1>
            <p class="mt-2 max-w-2xl text-sm text-zinc-600">
                {{ t('Protect your account with a strong password and two-factor authentication.') }}
            </p>
        </header>

        <div class="space-y-6">
            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                <div class="flex flex-wrap items-start justify-between gap-4">
                    <div>
                        <h2 class="text-base font-semibold">{{ t('Two-factor authentication') }}</h2>
                        <p class="mt-1 max-w-xl text-sm text-zinc-600">
                            {{ t('Add a second step at sign-in with an authenticator app on your phone.') }}
                        </p>
                    </div>
                    <span
                        :class="
                            twoFactorEnabled
                                ? 'rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-700 ring-1 ring-emerald-200 ring-inset'
                                : 'rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-600 ring-1 ring-zinc-200 ring-inset'
                        "
                    >
                        {{ twoFactorEnabled ? t('Enabled') : t('Not enabled') }}
                    </span>
                </div>

                <Form
                    v-if="!twoFactorEnabled && !setup"
                    action="/settings/two-factor"
                    method="post"
                    class="mt-5"
                    v-slot="{ processing }"
                >
                    <Button type="submit" :disabled="processing">
                        {{ t('Enable two-factor authentication') }}
                    </Button>
                </Form>

                <div v-if="setup" class="mt-6 space-y-5 border-t border-zinc-200 pt-6">
                    <p class="text-sm text-zinc-600">
                        {{ t('Scan this QR code with your authenticator app, or enter the setup key manually.') }}
                    </p>
                    <div class="flex flex-wrap items-start gap-6">
                        <div
                            :aria-label="t('Setup QR code')"
                            class="size-44 shrink-0 overflow-hidden rounded-lg bg-white p-2 ring-1 ring-zinc-200"
                            v-html="setup.qrCode"
                        />
                        <div class="space-y-1.5">
                            <p class="text-xs font-medium tracking-wide text-zinc-500 uppercase">
                                {{ t('Setup key') }}
                            </p>
                            <code class="block rounded-lg bg-zinc-100 px-3 py-2 font-mono text-sm break-all">
                                {{ setup.key }}
                            </code>
                        </div>
                    </div>
                    <Form
                        action="/settings/two-factor/confirm"
                        method="post"
                        ref="confirmForm"
                        :on-before="validateConfirm"
                        class="max-w-xs space-y-4"
                        v-slot="{ errors, processing }"
                    >
                        <Input
                            name="code"
                            type="text"
                            inputmode="numeric"
                            autocomplete="one-time-code"
                            :label="t('Code from your app')"
                            :error="errors.code"
                        />
                        <Button type="submit" :disabled="processing">{{ t('Confirm and enable') }}</Button>
                    </Form>
                </div>

                <div v-if="twoFactorEnabled" class="mt-6 space-y-5 border-t border-zinc-200 pt-6">
                    <div>
                        <h3 class="text-sm font-semibold">{{ t('Recovery codes') }}</h3>
                        <p class="mt-1 text-sm text-zinc-600">
                            {{ t('Keep these codes somewhere safe. Each code works once if you lose your phone.') }}
                        </p>
                        <ul
                            v-if="recoveryCodes && recoveryCodes.length > 0"
                            class="mt-3 grid max-w-md grid-cols-2 gap-2 font-mono text-sm"
                        >
                            <li v-for="code in recoveryCodes" :key="code" class="rounded-lg bg-zinc-100 px-3 py-1.5">
                                {{ code }}
                            </li>
                        </ul>
                        <p v-else class="mt-3 text-sm text-amber-700">
                            {{ t('You have no recovery codes left. Generate a new set now.') }}
                        </p>
                    </div>
                    <div class="flex flex-wrap gap-3">
                        <Form action="/settings/two-factor/recovery-codes" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="secondary" :disabled="processing">
                                {{ t('Generate new recovery codes') }}
                            </Button>
                        </Form>
                        <Form action="/settings/two-factor/disable" method="post" v-slot="{ processing }">
                            <Button type="submit" variant="secondary" :disabled="processing">
                                {{ t('Disable two-factor authentication') }}
                            </Button>
                        </Form>
                    </div>
                </div>
            </section>

            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                <h2 class="text-base font-semibold">{{ t('Change password') }}</h2>
                <p class="mt-1 max-w-xl text-sm text-zinc-600">
                    {{ t('Changing your password signs you out on every other device.') }}
                </p>
                <Form
                    action="/settings/password"
                    method="post"
                    ref="passwordForm"
                    :on-before="validatePassword"
                    reset-on-success
                    class="mt-5 max-w-md space-y-4"
                    v-slot="{ errors, processing }"
                >
                    <Input
                        name="current_password"
                        type="password"
                        :label="t('Current password')"
                        autocomplete="current-password"
                        :error="errors.current_password"
                    />
                    <Input
                        name="password"
                        type="password"
                        :label="t('New password')"
                        autocomplete="new-password"
                        :error="errors.password"
                    />
                    <Input
                        name="password_confirmation"
                        type="password"
                        :label="t('Confirm new password')"
                        autocomplete="new-password"
                        :error="errors.password_confirmation"
                    />
                    <Button type="submit" :disabled="processing">{{ t('Update password') }}</Button>
                </Form>
            </section>

            <section class="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                <h2 class="text-base font-semibold">{{ t('Sign out on other devices') }}</h2>
                <p class="mt-1 max-w-xl text-sm text-zinc-600">
                    {{ t('Enter your password to end every other signed-in session and remember-me cookie.') }}
                </p>
                <Form
                    action="/settings/other-devices/logout"
                    method="post"
                    ref="otherDevicesForm"
                    :on-before="validateOtherDevices"
                    reset-on-success
                    class="mt-5 max-w-md space-y-4"
                    v-slot="{ errors, processing }"
                >
                    <Input
                        name="password"
                        type="password"
                        :label="t('Password')"
                        autocomplete="current-password"
                        :error="errors.password"
                    />
                    <Button type="submit" variant="secondary" :disabled="processing">
                        {{ t('Sign out other devices') }}
                    </Button>
                </Form>
            </section>
        </div>
    </PanelLayout>
</template>
