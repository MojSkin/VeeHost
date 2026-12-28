import { usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import type { SharedProps } from '../types';

type Replacements = Record<string, string | number>;

export type Translator = (key: string, replacements?: Replacements) => string;

export function useTranslator(): Translator {
    const { translations } = usePage<SharedProps>().props;

    return (key, replacements = {}) => {
        let text = translations[key] ?? key;

        for (const [name, value] of Object.entries(replacements)) {
            text = text.replaceAll(`:${name}`, String(value));
        }

        return text;
    };
}

export function useDocumentDirection() {
    const { locale, direction } = usePage<SharedProps>().props;

    useEffect(() => {
        document.documentElement.lang = locale;
        document.documentElement.dir = direction;
    }, [locale, direction]);
}
