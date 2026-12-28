import { Form, Link } from '@inertiajs/react';

import { Button } from '../../components/ui/Button';
import { AppLayout } from '../../layouts/AppLayout';
import { useTranslator } from '../../lib/i18n';

type LocaleOption = {
    code: string;
    name: string;
};

type Entry = {
    key: string;
    value: string;
    overridden: boolean;
};

type Props = {
    locales: LocaleOption[];
    locale: string;
    entries: Entry[];
};

export default function Translations({ locales, locale, entries }: Props) {
    const t = useTranslator();
    const current = locales.find((option) => option.code === locale);

    return (
        <AppLayout title={t('Translations')}>
            <header className="mb-6">
                <h1 className="text-2xl font-semibold tracking-tight">{t('Translations')}</h1>
                <p className="mt-2 max-w-2xl text-sm text-zinc-600">
                    {t(
                        'Change interface strings for each language without editing code. Overrides are stored in the database and replace the language file values.',
                    )}
                </p>
            </header>

            <nav aria-label={t('Languages')} className="mb-6 flex flex-wrap gap-2">
                {locales.map((option) => (
                    <Link
                        key={option.code}
                        href={`/admin/translations?locale=${option.code}`}
                        aria-current={option.code === locale ? 'page' : undefined}
                        className={
                            option.code === locale
                                ? 'rounded-lg bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white'
                                : 'rounded-lg bg-white px-3 py-1.5 text-sm font-medium text-zinc-700 ring-1 ring-zinc-200 ring-inset hover:bg-zinc-50'
                        }
                    >
                        {option.name}
                    </Link>
                ))}
            </nav>

            <p className="mb-4 text-sm text-zinc-600">
                {t('Editing :language (:code)', { language: current?.name ?? locale, code: locale })}
            </p>

            <div className="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                <ul className="divide-y divide-zinc-200">
                    {entries.map((entry) => (
                        <li
                            key={entry.key}
                            className="grid gap-3 p-4 md:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)_auto] md:items-center"
                        >
                            <div className="min-w-0">
                                <p className="text-sm font-medium break-words text-zinc-900">{entry.key}</p>
                                {entry.overridden ? (
                                    <span className="mt-1 inline-block rounded-full bg-indigo-50 px-2 py-0.5 text-xs font-medium text-indigo-700 ring-1 ring-indigo-200 ring-inset">
                                        {t('Overridden')}
                                    </span>
                                ) : null}
                            </div>
                            <Form action="/admin/translations" method="post" className="contents">
                                {({ errors, processing }) => (
                                    <>
                                        <input type="hidden" name="locale" value={locale} />
                                        <input type="hidden" name="key" value={entry.key} />
                                        <label className="min-w-0">
                                            <span className="sr-only">
                                                {t('Translation for :key', { key: entry.key })}
                                            </span>
                                            <input
                                                name="value"
                                                type="text"
                                                defaultValue={entry.value}
                                                dir="auto"
                                                aria-invalid={errors.value ? true : undefined}
                                                className="block w-full rounded-lg border-0 bg-white px-3 py-1.5 text-sm text-zinc-900 shadow-xs ring-1 ring-inset ring-zinc-300 focus:ring-2 focus:ring-indigo-600 focus:ring-inset focus-visible:outline-none"
                                            />
                                            {errors.value ? (
                                                <p className="mt-1 text-sm text-red-600">{errors.value}</p>
                                            ) : null}
                                        </label>
                                        <Button type="submit" variant="secondary" disabled={processing}>
                                            {t('Save')}
                                        </Button>
                                    </>
                                )}
                            </Form>
                            {entry.overridden ? (
                                <Form
                                    action="/admin/translations/remove"
                                    method="post"

                                    className="md:col-start-3"
                                >
                                    {({ processing }) => (
                                        <>
                                            <input type="hidden" name="locale" value={locale} />
                                            <input type="hidden" name="key" value={entry.key} />
                                            <Button type="submit" variant="ghost" disabled={processing}>
                                                {t('Restore default')}
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            ) : null}
                        </li>
                    ))}
                </ul>
            </div>
        </AppLayout>
    );
}
