import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { Pagination } from '../../components/ui/Pagination';
import { PanelLayout } from '../../layouts/PanelLayout';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

type UserRow = {
    id: number;
    name: string;
    email: string;
    roles: string[];
    joined_at: string;
};

type Props = {
    users: UserRow[];
    filters: { q: string };
    pagination: PaginationMeta;
};

export default function AdminUsers({ users, filters, pagination }: Props) {
    const t = useTranslator();
    const [search, setSearch] = useState(filters.q);

    const submit = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();

        router.get('/admin/users', search.trim() ? { q: search.trim() } : {}, { preserveState: true, replace: true });
    };

    const clear = () => {
        setSearch('');
        router.get('/admin/users', {}, { preserveState: true, replace: true });
    };

    const joined = (value: string) => {
        const date = new Date(value);

        return Number.isNaN(date.getTime()) ? value : date.toLocaleDateString();
    };

    return (
        <PanelLayout title={t('Users')}>
            <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
                <div>
                    <h1 className="text-2xl font-semibold tracking-tight">{t('Users')}</h1>
                    <p className="mt-1 text-sm text-zinc-600">{t('View the accounts registered on the platform.')}</p>
                </div>
            </header>

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                <form
                    role="search"
                    onSubmit={submit}
                    className="flex flex-wrap items-center gap-2 border-b border-zinc-200 p-4"
                >
                    <label htmlFor="user-search" className="sr-only">
                        {t('Search users')}
                    </label>
                    <input
                        id="user-search"
                        name="q"
                        type="search"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        placeholder={t('Search by name or email')}
                        maxLength={100}
                        className="h-10 min-w-0 flex-1 rounded-lg border-0 bg-white px-3 text-sm text-zinc-900 ring-1 ring-zinc-300 ring-inset placeholder:text-zinc-400 focus:ring-2 focus:ring-indigo-600 focus:outline-none"
                    />
                    <Button type="submit">{t('Search')}</Button>
                    {filters.q ? (
                        <Button type="button" variant="ghost" onClick={clear}>
                            {t('Clear')}
                        </Button>
                    ) : null}
                </form>

                {users.length === 0 ? (
                    <EmptyState
                        title={filters.q ? t('No users match your search') : t('No users yet')}
                        description={
                            filters.q
                                ? t('Try a different name or email address.')
                                : t('Accounts will appear here after registration.')
                        }
                    />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="min-w-full divide-y divide-zinc-200 text-start text-sm">
                            <thead className="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                                <tr>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Name')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Email')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Roles')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Joined')}
                                    </th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-zinc-100">
                                {users.map((user) => (
                                    <tr key={user.id} className="hover:bg-zinc-50/60">
                                        <td className="px-6 py-4 font-medium whitespace-nowrap text-zinc-900">
                                            {user.name}
                                        </td>
                                        <td className="px-6 py-4 whitespace-nowrap text-zinc-600">{user.email}</td>
                                        <td className="px-6 py-4">
                                            {user.roles.length === 0 ? (
                                                <span className="text-zinc-400">—</span>
                                            ) : (
                                                <span className="flex flex-wrap gap-1.5">
                                                    {user.roles.map((role) => (
                                                        <Badge key={role} variant="accent">
                                                            {role}
                                                        </Badge>
                                                    ))}
                                                </span>
                                            )}
                                        </td>
                                        <td className="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                            {joined(user.joined_at)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}

                <Pagination meta={pagination} path="/admin/users" query={filters.q ? { q: filters.q } : {}} />
            </section>
        </PanelLayout>
    );
}
