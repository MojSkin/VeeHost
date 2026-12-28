import { Head, Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { LanguageSwitcher } from '../components/LanguageSwitcher';
import { useDocumentDirection, useTranslator } from '../lib/i18n';

type Props = {
    title: string;
    description?: string;
    children: ReactNode;
};

export function AuthLayout({ title, description, children }: Props) {
    const t = useTranslator();
    useDocumentDirection();

    return (
        <>
            <Head title={title} />
            <div className="relative flex min-h-screen bg-zinc-50 text-zinc-900">
                <div className="absolute end-6 top-6 z-20">
                    <LanguageSwitcher />
                </div>
                <aside className="relative hidden w-1/2 flex-col justify-between overflow-hidden bg-zinc-950 p-12 text-white lg:flex">
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute inset-0 bg-[radial-gradient(60%_50%_at_20%_0%,rgba(99,102,241,0.35),transparent),radial-gradient(40%_40%_at_100%_100%,rgba(16,185,129,0.2),transparent)]"
                    />
                    <Link href="/" className="relative flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                        <span
                            aria-hidden="true"
                            className="flex size-8 items-center justify-center rounded-lg bg-indigo-500 text-sm font-bold"
                        >
                            V
                        </span>
                        {t('VeeHost')}
                    </Link>
                    <div className="relative max-w-md space-y-4">
                        <p className="text-3xl leading-tight font-semibold tracking-tight">
                            {t('One control plane for every site you host.')}
                        </p>
                        <p className="text-base leading-relaxed text-zinc-400">
                            {t(
                                'Manage websites, domains, databases, certificates and deployments from a single secure panel.',
                            )}
                        </p>
                    </div>
                    <p className="relative text-sm text-zinc-500">{t('Managed hosting for modern applications.')}</p>
                </aside>

                <main className="flex w-full flex-1 items-center justify-center px-6 py-12 lg:w-1/2">
                    <div className="w-full max-w-sm">
                        <Link
                            href="/"
                            className="mb-10 inline-flex items-center gap-2.5 text-lg font-semibold tracking-tight lg:hidden"
                        >
                            <span
                                aria-hidden="true"
                                className="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                            >
                                V
                            </span>
                            {t('VeeHost')}
                        </Link>
                        <header className="mb-8 space-y-1.5">
                            <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
                            {description ? <p className="text-sm text-zinc-600">{description}</p> : null}
                        </header>
                        {children}
                    </div>
                </main>
            </div>
        </>
    );
}
