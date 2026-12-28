import { Form, Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { LanguageSwitcher } from '../components/LanguageSwitcher';
import { Button } from '../components/ui/Button';
import { cn } from '../lib/cn';
import { useDocumentDirection, useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

type Props = {
    title: string;
    children: ReactNode;
};

export function AppLayout({ title, children }: Props) {
    const t = useTranslator();
    useDocumentDirection();
    const { auth, status } = usePage<SharedProps>().props;
    const user = auth.user;
    const isAdmin = auth.permissions.includes('admin.access');
    const canManageTranslations = auth.permissions.includes('translations.manage');
    const pathname = typeof window !== 'undefined' ? window.location.pathname : '';
    const isAdminPage = pathname.startsWith('/admin');
    const isTranslationsPage = pathname.startsWith('/admin/translations');

    const navItems = [
        { href: '/dashboard', label: t('Dashboard'), active: !isAdminPage },
        ...(isAdmin
            ? [{ href: '/admin', label: t('Administration'), active: isAdminPage && !isTranslationsPage }]
            : []),
        ...(canManageTranslations
            ? [{ href: '/admin/translations', label: t('Translations'), active: isTranslationsPage }]
            : []),
    ];

    return (
        <>
            <Head title={title} />
            <div className="min-h-screen bg-zinc-50 text-zinc-900">
                <header className="border-b border-zinc-200 bg-white">
                    <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-6 px-6">
                        <div className="flex items-center gap-8">
                            <Link
                                href="/dashboard"
                                className="flex items-center gap-2.5 text-lg font-semibold tracking-tight"
                            >
                                <span
                                    aria-hidden="true"
                                    className="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                                >
                                    V
                                </span>
                                {t('VeeHost')}
                            </Link>
                            <nav aria-label={t('Main navigation')} className="hidden items-center gap-1 sm:flex">
                                {navItems.map((item) => (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        aria-current={item.active ? 'page' : undefined}
                                        className={cn(
                                            'rounded-lg px-3 py-2 text-sm font-medium transition-colors',
                                            item.active
                                                ? 'bg-zinc-100 text-zinc-900'
                                                : 'text-zinc-600 hover:bg-zinc-50 hover:text-zinc-900',
                                        )}
                                    >
                                        {item.label}
                                    </Link>
                                ))}
                            </nav>
                        </div>
                        <div className="flex items-center gap-3">
                            <LanguageSwitcher className="hidden sm:block" />
                            {user ? <span className="hidden text-sm text-zinc-600 md:inline">{user.email}</span> : null}
                            <Form action="/logout" method="post">
                                {({ processing }) => (
                                    <Button type="submit" variant="secondary" disabled={processing}>
                                        {t('Sign out')}
                                    </Button>
                                )}
                            </Form>
                        </div>
                    </div>
                </header>

                <main className="mx-auto max-w-6xl px-6 py-10">
                    {status ? (
                        <div
                            role="status"
                            className="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800"
                        >
                            {status}
                        </div>
                    ) : null}
                    {children}
                </main>
            </div>
        </>
    );
}
