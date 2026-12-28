import type { InputHTMLAttributes } from 'react';
import { useId } from 'react';

import { cn } from '../../lib/cn';

type Props = InputHTMLAttributes<HTMLInputElement> & {
    label: string;
    error?: string;
    hint?: string;
};

export function Input({ label, error, hint, className, id, ...props }: Props) {
    const generatedId = useId();
    const inputId = id ?? generatedId;
    const descriptionId = error ? `${inputId}-error` : hint ? `${inputId}-hint` : undefined;

    return (
        <div className="space-y-1.5">
            <label htmlFor={inputId} className="block text-sm font-medium text-zinc-800">
                {label}
            </label>
            <input
                id={inputId}
                aria-invalid={error ? true : undefined}
                aria-describedby={descriptionId}
                className={cn(
                    'block w-full rounded-lg border-0 bg-white px-3 py-2 text-sm text-zinc-900 shadow-xs ring-1 ring-inset ring-zinc-300',
                    'placeholder:text-zinc-400 focus:ring-2 focus:ring-inset focus:ring-indigo-600',
                    'focus-visible:outline-none disabled:bg-zinc-50 disabled:text-zinc-500',
                    error && 'ring-red-500 focus:ring-red-500',
                    className,
                )}
                {...props}
            />
            {error ? (
                <p id={`${inputId}-error`} className="text-sm text-red-600">
                    {error}
                </p>
            ) : hint ? (
                <p id={`${inputId}-hint`} className="text-sm text-zinc-500">
                    {hint}
                </p>
            ) : null}
        </div>
    );
}
