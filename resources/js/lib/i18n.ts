import { usePage } from '@inertiajs/vue3';
import { watchEffect } from 'vue';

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
    const page = usePage<SharedProps>();

    watchEffect(() => {
        if (typeof document === 'undefined') {
            return;
        }

        document.documentElement.lang = page.props.locale;
        document.documentElement.dir = page.props.direction;
    });
}
