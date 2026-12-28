import { usePage } from '@inertiajs/react';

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
