import { Form, Link } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';

export default function Register() {
    const t = useTranslator();

    return (
        <AuthLayout title={t('Create your account')} description={t('Start managing your hosting with VeeHost.')}>
            <Form
                action="/register"
                method="post"
                resetOnSuccess={['password', 'password_confirmation']}
                className="space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Input
                            name="name"
                            type="text"
                            label={t('Full name')}
                            autoComplete="name"
                            required
                            autoFocus
                            error={errors.name}
                        />
                        <Input
                            name="email"
                            type="email"
                            label={t('Email address')}
                            autoComplete="email"
                            placeholder="you@example.com"
                            required
                            error={errors.email}
                        />
                        <Input
                            name="password"
                            type="password"
                            label={t('Password')}
                            autoComplete="new-password"
                            required
                            hint={t('Use at least 8 characters.')}
                            error={errors.password}
                        />
                        <Input
                            name="password_confirmation"
                            type="password"
                            label={t('Confirm password')}
                            autoComplete="new-password"
                            required
                            error={errors.password_confirmation}
                        />
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Creating account...') : t('Create account')}
                        </Button>
                    </>
                )}
            </Form>

            <p className="mt-8 text-center text-sm text-zinc-600">
                {t('Already have an account?')}{' '}
                <Link href="/login" className="font-medium text-indigo-600 hover:text-indigo-500">
                    {t('Sign in')}
                </Link>
            </p>
        </AuthLayout>
    );
}
