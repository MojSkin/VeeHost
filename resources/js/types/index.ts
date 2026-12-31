export type AuthUser = {
    id: number;
    name: string;
    email: string;
};

export type PaginationMeta = {
    currentPage: number;
    lastPage: number;
    perPage: number;
    total: number;
    from: number | null;
    to: number | null;
};

export type LocaleOption = {
    code: string;
    name: string;
    direction: 'ltr' | 'rtl';
};

export type SharedProps = {
    name: string;
    locale: string;
    direction: 'ltr' | 'rtl';
    locales: LocaleOption[];
    translations: Record<string, string>;
    auth: {
        user: AuthUser | null;
        permissions: string[];
    };
    status?: string | null;
    unreadNotifications?: number;
};
