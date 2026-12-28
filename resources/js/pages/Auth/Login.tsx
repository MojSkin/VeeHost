import { Form, Link } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';

export default function Login() {
    const t = useTranslator();

    return (
        <AuthLayout
            title={t('Sign in to your account')}
            description={t('Welcome back. Enter your details to continue.')}
        >
            <Form action="/login" method="post" resetOnSuccess={['password']} className="space-y-5">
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
                        <Input
                            name="password"
                            type="password"
                            label={t('Password')}
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2 text-sm text-zinc-600">
                            <input
                                type="checkbox"
                                name="remember"
                                value="1"
                                className="size-4 rounded border-zinc-300 text-indigo-600 focus:ring-indigo-600"
                            />
                            {t('Remember me')}
                        </label>
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Signing in...') : t('Sign in')}
                        </Button>
                    </>
                )}
            </Form>

            <p className="mt-8 text-center text-sm text-zinc-600">
                {t("Don't have an account?")}{' '}
                <Link href="/register" className="font-medium text-indigo-600 hover:text-indigo-500">
                    {t('Create an account')}
                </Link>
            </p>
        </AuthLayout>
    );
}
