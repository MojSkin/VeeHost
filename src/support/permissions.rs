pub const ADMIN_ACCESS: &str = "admin.access";
pub const TRANSLATIONS_MANAGE: &str = "translations.manage";
pub const ROLES_VIEW: &str = "roles.view";
pub const ROLES_MANAGE: &str = "roles.manage";
pub const USERS_VIEW: &str = "users.view";
pub const USERS_MANAGE: &str = "users.manage";
pub const AUDIT_VIEW: &str = "audit.view";
pub const NODES_VIEW: &str = "nodes.view";
pub const NODES_MANAGE: &str = "nodes.manage";
pub const TENANTS_VIEW: &str = "tenants.view";
pub const TENANTS_MANAGE: &str = "tenants.manage";
pub const WEBSITES_VIEW: &str = "websites.view";
pub const WEBSITES_MANAGE: &str = "websites.manage";
pub const DOMAINS_VIEW: &str = "domains.view";
pub const DOMAINS_MANAGE: &str = "domains.manage";
pub const DATABASES_MANAGE: &str = "databases.manage";
pub const BACKUPS_MANAGE: &str = "backups.manage";
pub const PLANS_VIEW: &str = "plans.view";
pub const PLANS_MANAGE: &str = "plans.manage";
pub const BILLING_VIEW: &str = "billing.view";
pub const BILLING_MANAGE: &str = "billing.manage";
pub const DNS_VIEW: &str = "dns.view";
pub const DNS_MANAGE: &str = "dns.manage";
pub const RESELLER_VIEW: &str = "resellers.view";
pub const RESELLER_MANAGE: &str = "resellers.manage";
pub const SETTINGS_MANAGE: &str = "settings.manage";

pub const ADMIN_ROLE: &str = "admin";
pub const SUPER_ADMIN_ROLE: &str = "super_admin";
pub const CUSTOMER_ROLE: &str = "customer";
pub const RESELLER_ROLE: &str = "reseller";

pub struct Definition {
    pub name: &'static str,
    pub label: &'static str,
    pub group_name: &'static str,
}

pub const CATALOG: &[Definition] = &[
    Definition {
        name: ADMIN_ACCESS,
        label: "Access the admin panel",
        group_name: "Administration",
    },
    Definition {
        name: TRANSLATIONS_MANAGE,
        label: "Manage interface translations",
        group_name: "Administration",
    },
    Definition {
        name: SETTINGS_MANAGE,
        label: "Manage platform settings",
        group_name: "Administration",
    },
    Definition {
        name: "roles.view",
        label: "View roles and permissions",
        group_name: "Access control",
    },
    Definition {
        name: "roles.manage",
        label: "Create, update and delete roles",
        group_name: "Access control",
    },
    Definition {
        name: USERS_VIEW,
        label: "View users",
        group_name: "Access control",
    },
    Definition {
        name: USERS_MANAGE,
        label: "Create, update and suspend users",
        group_name: "Access control",
    },
    Definition {
        name: WEBSITES_VIEW,
        label: "View websites",
        group_name: "Hosting",
    },
    Definition {
        name: WEBSITES_MANAGE,
        label: "Create, update and delete websites",
        group_name: "Hosting",
    },
    Definition {
        name: DOMAINS_VIEW,
        label: "View domains",
        group_name: "Hosting",
    },
    Definition {
        name: DOMAINS_MANAGE,
        label: "Create and delete domains",
        group_name: "Hosting",
    },
    Definition {
        name: DATABASES_MANAGE,
        label: "Manage databases",
        group_name: "Hosting",
    },
    Definition {
        name: BACKUPS_MANAGE,
        label: "Manage backups and restores",
        group_name: "Operations",
    },
    Definition {
        name: DNS_VIEW,
        label: "View DNS providers, zones and records",
        group_name: "Infrastructure",
    },
    Definition {
        name: DNS_MANAGE,
        label: "Manage DNS providers, zones and records",
        group_name: "Infrastructure",
    },
    Definition {
        name: RESELLER_VIEW,
        label: "View reseller tenants",
        group_name: "Business",
    },
    Definition {
        name: RESELLER_MANAGE,
        label: "Create and manage reseller tenants",
        group_name: "Business",
    },
    Definition {
        name: PLANS_VIEW,
        label: "View hosting plans",
        group_name: "Business",
    },
    Definition {
        name: PLANS_MANAGE,
        label: "Create, update and delete hosting plans",
        group_name: "Business",
    },
    Definition {
        name: BILLING_VIEW,
        label: "View billing, subscriptions and usage",
        group_name: "Business",
    },
    Definition {
        name: BILLING_MANAGE,
        label: "Manage subscriptions, invoices and payments",
        group_name: "Business",
    },
    Definition {
        name: AUDIT_VIEW,
        label: "View the audit log",
        group_name: "Operations",
    },
    Definition {
        name: NODES_VIEW,
        label: "View server nodes",
        group_name: "Infrastructure",
    },
    Definition {
        name: NODES_MANAGE,
        label: "Register, update and remove server nodes",
        group_name: "Infrastructure",
    },
    Definition {
        name: TENANTS_VIEW,
        label: "View tenants",
        group_name: "Infrastructure",
    },
    Definition {
        name: TENANTS_MANAGE,
        label: "Create, update and remove tenants",
        group_name: "Infrastructure",
    },
];

pub const CUSTOMER_PERMISSIONS: &[&str] = &[
    "websites.view",
    "websites.manage",
    "domains.view",
    "domains.manage",
    DATABASES_MANAGE,
    "backups.manage",
    BILLING_VIEW,
    BILLING_MANAGE,
];

/// Permissions granted to the reseller role: customer access plus tenant management.
pub const RESELLER_PERMISSIONS: &[&str] = &[
    "websites.view",
    "websites.manage",
    "domains.view",
    "domains.manage",
    DATABASES_MANAGE,
    "backups.manage",
    BILLING_VIEW,
    BILLING_MANAGE,
    RESELLER_VIEW,
    RESELLER_MANAGE,
];
