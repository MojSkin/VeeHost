import { Form, Link, usePage } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';
import type { SharedProps } from '../../types';

export default function ForgotPassword() {
    const t = useTranslator();
    const { status } = usePage<SharedProps>().props;

    return (
        <AuthLayout
            title={t('Forgot your password?')}
            description={t('Enter your email address and we will send you a link to reset your password.')}
        >
            {status ? (
                <div
                    role="status"
                    className="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
                >
                    {status}
                </div>
            ) : null}

            <Form action="/forgot-password" method="post" className="space-y-5">
                {({ errors, processing }) => (
                    <>
                        <Input
                            name="email"
                            type="email"
                            label={t('Email address')}
                            autoComplete="email"
                            placeholder="you@example.com"
                            required
                            autoFocus
                            error={errors.email}
                        />
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Sending...') : t('Send reset link')}
                        </Button>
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
