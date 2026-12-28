import { Link } from '@inertiajs/react';

import { cn } from '../../lib/cn';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

type Props = {
    meta: PaginationMeta;
    path: string;
    query?: Record<string, string>;
};

const linkClass =
    'inline-flex h-9 min-w-9 items-center justify-center rounded-lg px-3 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-600';

export function Pagination({ meta, path, query = {} }: Props) {
    const t = useTranslator();

    if (meta.total === 0) {
        return null;
    }

    const href = (page: number) => {
        const params = new URLSearchParams(query);

        if (page > 1) {
            params.set('page', String(page));
        } else {
            params.delete('page');
        }

        const search = params.toString();

        return search ? `${path}?${search}` : path;
    };

    const pages: number[] = [];
    const start = Math.max(1, meta.currentPage - 2);
    const end = Math.min(meta.lastPage, meta.currentPage + 2);

    for (let page = start; page <= end; page += 1) {
        pages.push(page);
    }

    return (
        <nav
            aria-label={t('Pagination')}
            className="flex flex-wrap items-center justify-between gap-4 border-t border-zinc-200 px-6 py-4"
        >
            <p className="text-sm text-zinc-600" aria-live="polite">
                {meta.from !== null && meta.to !== null
                    ? t('Showing :from to :to of :total results', {
                          from: meta.from,
                          to: meta.to,
                          total: meta.total,
                      })
                    : t('Total results: :total', { total: meta.total })}
            </p>
            <div className="flex items-center gap-1">
                {meta.currentPage > 1 ? (
                    <Link
                        href={href(meta.currentPage - 1)}
                        rel="prev"
                        className={cn(linkClass, 'text-zinc-700 hover:bg-zinc-100')}
                    >
                        {t('Previous')}
                    </Link>
                ) : (
                    <span aria-disabled="true" className={cn(linkClass, 'text-zinc-300')}>
                        {t('Previous')}
                    </span>
                )}
                {pages.map((page) => (
                    <Link
                        key={page}
                        href={href(page)}
                        aria-current={page === meta.currentPage ? 'page' : undefined}
                        aria-label={t('Page :page', { page })}
                        className={cn(
                            linkClass,
                            page === meta.currentPage ? 'bg-indigo-600 text-white' : 'text-zinc-700 hover:bg-zinc-100',
                        )}
                    >
                        {page}
                    </Link>
                ))}
                {meta.currentPage < meta.lastPage ? (
                    <Link
                        href={href(meta.currentPage + 1)}
                        rel="next"
                        className={cn(linkClass, 'text-zinc-700 hover:bg-zinc-100')}
                    >
                        {t('Next')}
                    </Link>
                ) : (
                    <span aria-disabled="true" className={cn(linkClass, 'text-zinc-300')}>
                        {t('Next')}
                    </span>
                )}
            </div>
        </nav>
    );
}
