import { Form, usePage } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AppLayout } from '../../layouts/AppLayout';
import { useTranslator } from '../../lib/i18n';
import type { SharedProps } from '../../types';

type Setup = {
    qrCode: string;
    key: string;
};

type Props = {
    twoFactorEnabled: boolean;
    setup: Setup | null;
    recoveryCodes: string[] | null;
};

export default function Security({ twoFactorEnabled, setup, recoveryCodes }: Props) {
    const t = useTranslator();
    const { status } = usePage<SharedProps>().props;

    return (
        <AppLayout title={t('Security')}>
            <header className="mb-8">
                <h1 className="text-2xl font-semibold tracking-tight">{t('Security')}</h1>
                <p className="mt-2 max-w-2xl text-sm text-zinc-600">
                    {t('Protect your account with a strong password and two-factor authentication.')}
                </p>
            </header>

            {status ? (
                <div
                    role="status"
                    className="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
                >
                    {status}
                </div>
            ) : null}

            <div className="space-y-6">
                <section className="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <h2 className="text-base font-semibold">{t('Two-factor authentication')}</h2>
                            <p className="mt-1 max-w-xl text-sm text-zinc-600">
                                {t('Add a second step at sign-in with an authenticator app on your phone.')}
                            </p>
                        </div>
                        <span
                            className={
                                twoFactorEnabled
                                    ? 'rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-700 ring-1 ring-emerald-200 ring-inset'
                                    : 'rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-600 ring-1 ring-zinc-200 ring-inset'
                            }
                        >
                            {twoFactorEnabled ? t('Enabled') : t('Not enabled')}
                        </span>
                    </div>

                    {!twoFactorEnabled && !setup ? (
                        <Form action="/settings/two-factor" method="post" className="mt-5">
                            {({ processing }) => (
                                <Button type="submit" disabled={processing}>
                                    {t('Enable two-factor authentication')}
                                </Button>
                            )}
                        </Form>
                    ) : null}

                    {setup ? (
                        <div className="mt-6 space-y-5 border-t border-zinc-200 pt-6">
                            <p className="text-sm text-zinc-600">
                                {t('Scan this QR code with your authenticator app, or enter the setup key manually.')}
                            </p>
                            <div className="flex flex-wrap items-start gap-6">
                                <div
                                    aria-label={t('Setup QR code')}
                                    className="size-44 shrink-0 overflow-hidden rounded-lg bg-white p-2 ring-1 ring-zinc-200"
                                    dangerouslySetInnerHTML={{ __html: setup.qrCode }}
                                />
                                <div className="space-y-1.5">
                                    <p className="text-xs font-medium tracking-wide text-zinc-500 uppercase">
                                        {t('Setup key')}
                                    </p>
                                    <code className="block rounded-lg bg-zinc-100 px-3 py-2 font-mono text-sm break-all">
                                        {setup.key}
                                    </code>
                                </div>
                            </div>
                            <Form action="/settings/two-factor/confirm" method="post" className="max-w-xs space-y-4">
                                {({ errors, processing }) => (
                                    <>
                                        <Input
                                            name="code"
                                            type="text"
                                            inputMode="numeric"
                                            autoComplete="one-time-code"
                                            label={t('Code from your app')}
                                            required
                                            error={errors.code}
                                        />
                                        <Button type="submit" disabled={processing}>
                                            {t('Confirm and enable')}
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </div>
                    ) : null}

                    {twoFactorEnabled ? (
                        <div className="mt-6 space-y-5 border-t border-zinc-200 pt-6">
                            <div>
                                <h3 className="text-sm font-semibold">{t('Recovery codes')}</h3>
                                <p className="mt-1 text-sm text-zinc-600">
                                    {t('Keep these codes somewhere safe. Each code works once if you lose your phone.')}
                                </p>
                                {recoveryCodes && recoveryCodes.length > 0 ? (
                                    <ul className="mt-3 grid max-w-md grid-cols-2 gap-2 font-mono text-sm">
                                        {recoveryCodes.map((code) => (
                                            <li key={code} className="rounded-lg bg-zinc-100 px-3 py-1.5">
                                                {code}
                                            </li>
                                        ))}
                                    </ul>
                                ) : (
                                    <p className="mt-3 text-sm text-amber-700">
                                        {t('You have no recovery codes left. Generate a new set now.')}
                                    </p>
                                )}
                            </div>
                            <div className="flex flex-wrap gap-3">
                                <Form action="/settings/two-factor/recovery-codes" method="post">
                                    {({ processing }) => (
                                        <Button type="submit" variant="secondary" disabled={processing}>
                                            {t('Generate new recovery codes')}
                                        </Button>
                                    )}
                                </Form>
                                <Form action="/settings/two-factor/disable" method="post">
                                    {({ processing }) => (
                                        <Button type="submit" variant="secondary" disabled={processing}>
                                            {t('Disable two-factor authentication')}
                                        </Button>
                                    )}
                                </Form>
                            </div>
                        </div>
                    ) : null}
                </section>

                <section className="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold">{t('Change password')}</h2>
                    <p className="mt-1 max-w-xl text-sm text-zinc-600">
                        {t('Changing your password signs you out on every other device.')}
                    </p>
                    <Form action="/settings/password" method="post" resetOnSuccess className="mt-5 max-w-md space-y-4">
                        {({ errors, processing }) => (
                            <>
                                <Input
                                    name="current_password"
                                    type="password"
                                    label={t('Current password')}
                                    autoComplete="current-password"
                                    required
                                    error={errors.current_password}
                                />
                                <Input
                                    name="password"
                                    type="password"
                                    label={t('New password')}
                                    autoComplete="new-password"
                                    required
                                    error={errors.password}
                                />
                                <Input
                                    name="password_confirmation"
                                    type="password"
                                    label={t('Confirm new password')}
                                    autoComplete="new-password"
                                    required
                                    error={errors.password_confirmation}
                                />
                                <Button type="submit" disabled={processing}>
                                    {t('Update password')}
                                </Button>
                            </>
                        )}
                    </Form>
                </section>

                <section className="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs">
                    <h2 className="text-base font-semibold">{t('Sign out on other devices')}</h2>
                    <p className="mt-1 max-w-xl text-sm text-zinc-600">
                        {t('Enter your password to end every other signed-in session and remember-me cookie.')}
                    </p>
                    <Form
                        action="/settings/other-devices/logout"
                        method="post"
                        resetOnSuccess
                        className="mt-5 max-w-md space-y-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Input
                                    name="password"
                                    type="password"
                                    label={t('Password')}
                                    autoComplete="current-password"
                                    required
                                    error={errors.password}
                                />
                                <Button type="submit" variant="secondary" disabled={processing}>
                                    {t('Sign out other devices')}
                                </Button>
                            </>
                        )}
                    </Form>
                </section>
            </div>
        </AppLayout>
    );
}
