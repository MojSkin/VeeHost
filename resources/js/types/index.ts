export type AuthUser = {
    id: number;
    name: string;
    email: string;
};

export type SharedProps = {
    name: string;
    locale: string;
    direction: 'ltr' | 'rtl';
    translations: Record<string, string>;
    auth: {
        user: AuthUser | null;
        permissions: string[];
    };
    status?: string | null;
};
