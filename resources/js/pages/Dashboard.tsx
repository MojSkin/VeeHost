import { usePage } from '@inertiajs/react';

import { AppLayout } from '../layouts/AppLayout';
import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

export default function Dashboard() {
    const t = useTranslator();
    const { auth } = usePage<SharedProps>().props;
    const user = auth.user;

    return (
        <AppLayout title={t('Dashboard')}>
            <section className="rounded-xl border border-zinc-200 bg-white p-8 shadow-xs">
                <h1 className="text-2xl font-semibold tracking-tight">
                    {user ? t('Welcome, :name', { name: user.name }) : t('Welcome')}
                </h1>
                <p className="mt-2 max-w-2xl text-sm leading-relaxed text-zinc-600">
                    {t(
                        'Your account is ready. Websites, domains, databases and deployments will appear here as the control plane grows.',
                    )}
                </p>
            </section>
        </AppLayout>
    );
}
