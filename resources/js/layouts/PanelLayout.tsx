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

type NavItem = {
    href: string;
    label: string;
    active: boolean;
};

type NavGroup = {
    label: string | null;
    items: NavItem[];
};

export function PanelLayout({ title, children }: Props) {
    const t = useTranslator();
    useDocumentDirection();
    const { auth, status } = usePage<SharedProps>().props;
    const permissions = auth.permissions;
    const pathname = typeof window !== 'undefined' ? window.location.pathname : '';

    const isActive = (href: string) => pathname === href || pathname.startsWith(`${href}/`);

    const groups: NavGroup[] = [
        {
            label: null,
            items: [{ href: '/dashboard', label: t('Dashboard'), active: isActive('/dashboard') }],
        },
        ...(permissions.includes('admin.access')
            ? [
                  {
                      label: t('Administration'),
                      items: [
                          {
                              href: '/admin',
                              label: t('Overview'),
                              active: pathname === '/admin',
                          },
                          ...(permissions.includes('users.view')
                              ? [{ href: '/admin/users', label: t('Users'), active: isActive('/admin/users') }]
                              : []),
                          ...(permissions.includes('audit.view')
                              ? [
                                    {
                                        href: '/admin/audit-logs',
                                        label: t('Audit log'),
                                        active: isActive('/admin/audit-logs'),
                                    },
                                ]
                              : []),
                          ...(permissions.includes('translations.manage')
                              ? [
                                    {
                                        href: '/admin/translations',
                                        label: t('Translations'),
                                        active: isActive('/admin/translations'),
                                    },
                                ]
                              : []),
                      ],
                  },
              ]
            : []),
        {
            label: t('Account'),
            items: [{ href: '/settings/security', label: t('Security'), active: isActive('/settings/security') }],
        },
    ];

    const linkClass = (active: boolean) =>
        cn(
            'flex items-center rounded-lg px-3 py-2 text-sm font-medium transition-colors',
            'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600',
            active ? 'bg-zinc-900 text-white' : 'text-zinc-700 hover:bg-zinc-100 hover:text-zinc-900',
        );

    return (
        <>
            <Head title={title} />
            <div className="min-h-screen bg-zinc-50 text-zinc-900 lg:flex">
                <aside className="hidden w-64 shrink-0 border-e border-zinc-200 bg-white lg:flex lg:flex-col">
                    <div className="flex h-16 items-center border-b border-zinc-200 px-5">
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
                    </div>
                    <nav aria-label={t('Main navigation')} className="flex-1 space-y-6 px-3 py-5">
                        {groups.map((group, index) => (
                            <div key={group.label ?? `group-${index}`}>
                                {group.label ? (
                                    <p className="px-3 pb-2 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                                        {group.label}
                                    </p>
                                ) : null}
                                <ul className="space-y-1">
                                    {group.items.map((item) => (
                                        <li key={item.href}>
                                            <Link
                                                href={item.href}
                                                aria-current={item.active ? 'page' : undefined}
                                                className={linkClass(item.active)}
                                            >
                                                {item.label}
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        ))}
                    </nav>
                    <div className="border-t border-zinc-200 px-5 py-4">
                        {auth.user ? (
                            <>
                                <p className="truncate text-sm font-medium text-zinc-900">{auth.user.name}</p>
                                <p className="truncate text-xs text-zinc-500">{auth.user.email}</p>
                            </>
                        ) : null}
                    </div>
                </aside>

                <div className="flex min-w-0 flex-1 flex-col">
                    <header className="sticky top-0 z-10 flex h-16 items-center justify-between gap-4 border-b border-zinc-200 bg-white px-4 sm:px-6">
                        <Link
                            href="/dashboard"
                            className="flex items-center gap-2.5 text-base font-semibold tracking-tight lg:hidden"
                        >
                            <span
                                aria-hidden="true"
                                className="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                            >
                                V
                            </span>
                            {t('VeeHost')}
                        </Link>
                        <p className="hidden text-sm font-medium text-zinc-600 lg:block">{title}</p>
                        <div className="flex items-center gap-3">
                            <LanguageSwitcher className="hidden sm:block" />
                            <Form action="/logout" method="post">
                                {({ processing }) => (
                                    <Button type="submit" variant="secondary" disabled={processing}>
                                        {t('Sign out')}
                                    </Button>
                                )}
                            </Form>
                        </div>
                    </header>

                    <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-8 sm:px-6 lg:py-10">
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
            </div>
        </>
    );
}
