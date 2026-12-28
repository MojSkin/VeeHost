import { Form } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';

type Props = {
    token: string;
    email: string;
};

export default function ResetPassword({ token, email }: Props) {
    const t = useTranslator();

    return (
        <AuthLayout title={t('Reset your password')} description={t('Choose a new password for your account.')}>
            <Form action="/reset-password" method="post" className="space-y-5">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <Input
                            name="email"
                            type="email"
                            label={t('Email address')}
                            autoComplete="username"
                            defaultValue={email}
                            readOnly
                            error={errors.email}
                        />
                        <Input
                            name="password"
                            type="password"
                            label={t('New password')}
                            autoComplete="new-password"
                            required
                            autoFocus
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
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Saving...') : t('Reset password')}
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
