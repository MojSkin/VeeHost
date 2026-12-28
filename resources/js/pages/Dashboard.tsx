import { Form, Head, usePage } from '@inertiajs/react';

import { Button } from '../components/ui/Button';
import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

export default function Dashboard() {
    const t = useTranslator();
    const { auth } = usePage<SharedProps>().props;
    const user = auth.user;

    return (
        <>
            <Head title={t('Dashboard')} />
            <div className="min-h-screen bg-zinc-50 text-zinc-900">
                <header className="border-b border-zinc-200 bg-white">
                    <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-6">
                        <span className="flex items-center gap-2.5 text-lg font-semibold tracking-tight">
                            <span
                                aria-hidden="true"
                                className="flex size-8 items-center justify-center rounded-lg bg-indigo-600 text-sm font-bold text-white"
                            >
                                V
                            </span>
                            {t('VeeHost')}
                        </span>
                        <div className="flex items-center gap-4">
                            {user ? <span className="hidden text-sm text-zinc-600 sm:inline">{user.email}</span> : null}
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
                </main>
            </div>
        </>
    );
}
