import type { HTMLAttributes } from 'react';

import { cn } from '../../lib/cn';

type Variant = 'neutral' | 'accent' | 'success' | 'warning';

type Props = HTMLAttributes<HTMLSpanElement> & {
    variant?: Variant;
};

const variants: Record<Variant, string> = {
    neutral: 'bg-zinc-100 text-zinc-700 ring-zinc-500/10',
    accent: 'bg-indigo-50 text-indigo-700 ring-indigo-600/20',
    success: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    warning: 'bg-amber-50 text-amber-800 ring-amber-600/20',
};

export function Badge({ variant = 'neutral', className, ...props }: Props) {
    return (
        <span
            className={cn(
                'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset',
                variants[variant],
                className,
            )}
            {...props}
        />
    );
}
