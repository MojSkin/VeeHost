import type { ReactNode } from 'react';

type Props = {
    title: string;
    description?: string;
    action?: ReactNode;
};

export function EmptyState({ title, description, action }: Props) {
    return (
        <div className="flex flex-col items-center justify-center gap-2 px-6 py-14 text-center">
            <p className="text-sm font-semibold text-zinc-900">{title}</p>
            {description ? <p className="max-w-sm text-sm text-zinc-500">{description}</p> : null}
            {action ? <div className="mt-2">{action}</div> : null}
        </div>
    );
}
