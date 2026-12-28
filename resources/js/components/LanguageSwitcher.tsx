import { Form, usePage } from '@inertiajs/react';

import { useTranslator } from '../lib/i18n';
import type { SharedProps } from '../types';

type Props = {
    className?: string;
};

export function LanguageSwitcher({ className }: Props) {
    const t = useTranslator();
    const { locale, locales } = usePage<SharedProps>().props;

    return (
        <Form action="/locale" method="post" className={className}>
            {({ processing }) => (
                <select
                    name="locale"
                    aria-label={t('Language')}
                    defaultValue={locale}
                    disabled={processing}
                    onChange={(event) => event.currentTarget.form?.requestSubmit()}
                    className="h-9 rounded-lg border-0 bg-white py-0 ps-3 pe-8 text-sm text-zinc-700 shadow-xs ring-1 ring-inset ring-zinc-300 focus:ring-2 focus:ring-indigo-600 focus:ring-inset focus-visible:outline-none disabled:text-zinc-400"
                >
                    {locales.map((option) => (
                        <option key={option.code} value={option.code}>
                            {option.name}
                        </option>
                    ))}
                </select>
            )}
        </Form>
    );
}
