import { Form } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { AuthLayout } from '../../layouts/AuthLayout';
import { useTranslator } from '../../lib/i18n';

export default function ConfirmPassword() {
    const t = useTranslator();

    return (
        <AuthLayout
            title={t('Confirm your password')}
            description={t('This is a secure area. Confirm your password before you continue.')}
        >
            <Form action="/confirm-password" method="post" className="space-y-5">
                {({ errors, processing }) => (
                    <>
                        <Input
                            name="password"
                            type="password"
                            label={t('Password')}
                            autoComplete="current-password"
                            required
                            autoFocus
                            error={errors.password}
                        />
                        <Button type="submit" className="w-full" disabled={processing}>
                            {processing ? t('Confirming...') : t('Confirm')}
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
