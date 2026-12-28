import { Link } from '@inertiajs/react';

import { PanelLayout } from '../../layouts/PanelLayout';
import { useTranslator } from '../../lib/i18n';

type Props = {
    metrics: {
        users: number;
        roles: number;
    };
    permissions: string[];
};

export default function AdminDashboard({ metrics, permissions }: Props) {
    const t = useTranslator();

    const cards = [
        { label: t('Users'), value: metrics.users, href: '/admin/users' },
        { label: t('Roles'), value: metrics.roles, href: '/admin' },
    ];

    return (
        <PanelLayout title={t('Administration')}>
            <header className="mb-8">
                <h1 className="text-2xl font-semibold tracking-tight">{t('Administration')}</h1>
                <p className="mt-2 max-w-2xl text-sm text-zinc-600">
                    {t('Monitor the platform and manage access for your team.')}
                </p>
            </header>

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                {cards.map((card) => (
                    <Link
                        key={card.label}
                        href={card.href}
                        className="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs transition-colors hover:border-zinc-300 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600"
                    >
                        <h2 className="text-sm font-medium text-zinc-600">{card.label}</h2>
                        <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">{card.value}</p>
                    </Link>
                ))}
                <section className="rounded-xl border border-zinc-200 bg-white p-6 shadow-xs sm:col-span-2 lg:col-span-1">
                    <h2 className="text-sm font-medium text-zinc-600">{t('Your permissions')}</h2>
                    <p className="mt-2 text-3xl font-semibold tracking-tight tabular-nums">{permissions.length}</p>
                    <p className="mt-1 text-sm text-zinc-500">{t('Granted through your roles.')}</p>
                </section>
            </div>
        </PanelLayout>
    );
}
