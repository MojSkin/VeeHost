import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';

export default function TwoFactorChallenge() {
    const t = useTranslator();
    const [recovery, setRecovery] = useState(false);

    return (
        <AuthLayout
            title={t('Two-factor authentication')}
            description={
                recovery
                    ? t('Enter one of the recovery codes you saved when you enabled two-factor authentication.')
                    : t('Enter the six-digit code from your authenticator app.')
            }
        >
            <Form action="/two-factor-challenge" method="post" className="space-y-5">
                {({ errors, processing }) => (
                    <>
                        <Input
                            name="code"
                            type="text"
                            inputMode={recovery ? 'text' : 'numeric'}
                            autoComplete="one-time-code"
                            label={recovery ? t('Recovery code') : t('Authentication code')}
                            required
                            autoFocus
                            error={errors.code}
                        />
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Verifying...') : t('Verify')}
                        </Button>
                        <button
                            type="button"
                            onClick={() => setRecovery((value) => !value)}
                            className="w-full text-center text-sm font-medium text-indigo-600 hover:text-indigo-500"
                        >
                            {recovery ? t('Use an authenticator code') : t('Use a recovery code')}
                        </button>
                    </>
                )}
            </Form>

            <p className="mt-8 text-center text-sm text-zinc-600">
                <Link href="/login" className="font-medium text-indigo-600 hover:text-indigo-500">
                    {t('Back to sign in')}
                </Link>
            </p>
        </AuthLayout>
    );
}
