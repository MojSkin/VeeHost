import { Badge } from '../../components/ui/Badge';
import { EmptyState } from '../../components/ui/EmptyState';
import { Pagination } from '../../components/ui/Pagination';
import { PanelLayout } from '../../layouts/PanelLayout';
import { useTranslator } from '../../lib/i18n';
import type { PaginationMeta } from '../../types';

type AuditLogRow = {
    id: number;
    action: string;
    description: string | null;
    actor_name: string | null;
    actor_email: string | null;
    created_at: string;
};

type Props = {
    logs: AuditLogRow[];
    pagination: PaginationMeta;
};

export default function AdminAuditLogs({ logs, pagination }: Props) {
    const t = useTranslator();

    const timestamp = (value: string) => {
        const date = new Date(value);

        return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
    };

    return (
        <PanelLayout title={t('Audit logs')}>
            <header className="mb-6">
                <h1 className="text-2xl font-semibold tracking-tight">{t('Audit logs')}</h1>
                <p className="mt-1 text-sm text-zinc-600">
                    {t('Review important events and changes made on the platform.')}
                </p>
            </header>

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs">
                {logs.length === 0 ? (
                    <EmptyState
                        title={t('No audit entries yet')}
                        description={t('Events like sign-ins and security changes will appear here.')}
                    />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="min-w-full divide-y divide-zinc-200 text-start text-sm">
                            <thead className="bg-zinc-50 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                                <tr>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Time')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Action')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Actor')}
                                    </th>
                                    <th scope="col" className="px-6 py-3 text-start">
                                        {t('Description')}
                                    </th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-zinc-100">
                                {logs.map((log) => (
                                    <tr key={log.id} className="align-top hover:bg-zinc-50/60">
                                        <td className="px-6 py-4 whitespace-nowrap text-zinc-600 tabular-nums">
                                            {timestamp(log.created_at)}
                                        </td>
                                        <td className="px-6 py-4 whitespace-nowrap">
                                            <Badge variant="accent">{log.action}</Badge>
                                        </td>
                                        <td className="px-6 py-4 whitespace-nowrap">
                                            {log.actor_email ? (
                                                <>
                                                    <p className="font-medium text-zinc-900">
                                                        {log.actor_name ?? log.actor_email}
                                                    </p>
                                                    <p className="text-xs text-zinc-500">{log.actor_email}</p>
                                                </>
                                            ) : (
                                                <span className="text-zinc-500">{t('System')}</span>
                                            )}
                                        </td>
                                        <td className="px-6 py-4 text-zinc-600">{log.description ?? '—'}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}

                <Pagination meta={pagination} path="/admin/audit-logs" />
            </section>
        </PanelLayout>
    );
}
