use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequirePassword};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    admin, admin_billing, admin_dns, admin_email, admin_roles, admin_security, admin_tenants, admin_users, api_tokens, audit_logs, auth, backups, billing, cron, dashboard, databases, deployments, dns, domains, files, locale, monitoring, node_jobs, nodes, otp, passwords, processes, security,
    notifications, quotas, reseller, ssl, translations, two_factor, website_logs, website_settings, websites, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.post("/locale", locale::update);

    route.post("/otp/send", otp::send).middleware(Throttle::per_minute(10));
    route.post("/otp/verify", otp::verify).middleware(Throttle::per_minute(10));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login).middleware(Throttle::per_minute(20));
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(20));

        route.get("/two-factor-challenge", two_factor::show_challenge);
        route.post("/two-factor-challenge", two_factor::challenge);

        route.get("/forgot-password", passwords::show_forgot_password);
        route
            .post("/forgot-password", passwords::send_reset_link)
            .middleware(Throttle::per_minute(10));
        route.get("/reset-password/{token}", passwords::show_reset_password);
        route
            .post("/reset-password", passwords::reset_password)
            .middleware(Throttle::per_minute(10));
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.get("/notifications", notifications::index);
        route.post("/notifications/preferences", notifications::update_preferences);
        route.post("/notifications/read-all", notifications::mark_all_read);
        route.post("/notifications/{notification}/read", notifications::mark_read);
        route.get("/billing", billing::index);
        route.post("/billing/subscribe", billing::subscribe);
        route.post("/billing/cancel", billing::cancel);
        route.post("/logout", auth::logout);

        route.get("/reseller", reseller::index);
        route.post("/reseller/tenants", reseller::store_tenant);
        route.post("/reseller/tenants/{tenant}/suspend", reseller::suspend_tenant);
        route.post("/reseller/tenants/{tenant}/activate", reseller::activate_tenant);
        route.post("/reseller/tenants/{tenant}/users", reseller::add_member);
        route.post("/reseller/tenants/{tenant}/users/{user}/delete", reseller::remove_member);

        route.get("/websites", websites::index);
        route.post("/websites", websites::store);
        route.post("/websites/{website}/update", websites::update);
        route.post("/websites/{website}/delete", websites::destroy);
        route.post("/websites/{website}/sync", websites::sync);
        route.post("/websites/{website}/quotas", quotas::update);
        route.post("/websites/{website}/process/create", processes::create);
        route.post("/websites/{website}/process/start", processes::start);
        route.post("/websites/{website}/process/stop", processes::stop);
        route.post("/websites/{website}/process/restart", processes::restart);
        route.get("/websites/{website}/process/logs", processes::logs);
        route.get("/websites/{website}/cron", cron::index);
        route.post("/websites/{website}/cron", cron::store);
        route.post("/cron-jobs/{cron}/toggle", cron::toggle);
        route.post("/cron-jobs/{cron}/delete", cron::destroy);
        route.get("/websites/{website}/backups", backups::index);
        route.post("/websites/{website}/backups", backups::store);
        route.post("/backups/{backup}/restore", backups::restore);
        route.post("/backups/{backup}/delete", backups::destroy);
        route.get("/backups/{backup}/download", backups::download);
        route.get("/websites/{website}/logs", website_logs::index);
        route.get("/websites/{website}/releases", deployments::index);
        route.post("/websites/{website}/deploy/zip", deployments::deploy_zip);
        route.post("/websites/{website}/deploy/git", deployments::deploy_git);
        route.post("/websites/{website}/releases/{release}/rollback", deployments::rollback);
        route.post("/websites/{website}/domains", domains::store);
        route.post("/domains/{domain}/delete", domains::destroy);
        route.get("/websites/{website}/dns", dns::index);
        route.post("/websites/{website}/dns/zones", dns::store_zone);
        route.post("/dns-zones/{zone}/records", dns::store_record);
        route.post("/dns-zones/{zone}/sync", dns::sync_zone);
        route.post("/dns-zones/{zone}/delete", dns::destroy_zone);
        route.post("/dns-records/{record}/delete", dns::destroy_record);
        route.post("/domains/{domain}/ssl/issue", ssl::issue);
        route.post("/domains/{domain}/ssl/enable", ssl::enable);
        route.post("/domains/{domain}/ssl/renew", ssl::renew_domain);
        route.post("/ssl-certificates/{certificate}/renew", ssl::renew);
        route.post("/ssl-certificates/{certificate}/deploy", ssl::deploy);
        route.get("/databases", databases::index);
        route.post("/websites/{website}/databases", databases::store);
        route.post("/databases/{database}/delete", databases::destroy);
        route.post("/databases/{database}/backups", databases::backup);
        route.post("/databases/{database}/backup", databases::backup);
        route.post("/database-backups/{backup}/restore", databases::restore);
        route.post("/database-backups/{backup}/restore-backup", databases::restore);
        route.post("/databases/{database}/backups/{backup}/restore", databases::restore);
        route.post("/database-backups/{backup}/delete", databases::destroy_backup);
        route.get("/database-backups/{backup}/download", databases::download_backup);
        route.get("/databases/{database}/backups/{backup}/download", databases::download_backup);
        route.post("/databases/{database}/backups/{backup}/delete", databases::destroy_backup);
        route.post("/databases/{database}/export", databases::export);
        route.post("/databases/{database}/dump", databases::export);
        route.post("/databases/{database}/import", databases::import);
        route.post("/databases/{database}/backup-schedule", databases::backup_schedule);
        route.post("/databases/{database}/schedule-backup", databases::backup_schedule);
        route.post("/databases/{database}/backup/schedule", databases::backup_schedule);
        route.post("/databases/{database}/users", databases::store_user);
        route.post(
            "/database-users/{database_user}/rotate-password",
            databases::rotate_password,
        );
        route.post(
            "/database-users/{database_user}/retry-password-rotation",
            databases::retry_password_rotation,
        );
        route.post("/database-users/{database_user}/delete", databases::destroy_user);
        route.get("/database-users/{database_user}/password", databases::reveal_password);
        route.post("/database-users/{database_user}/password", databases::reveal_password);
        route.post("/databases/{database}/grants", databases::grant);
        route.post("/database-permissions/{permission}/delete", databases::revoke);
        route.get("/websites/{website}/files", files::index);
        route.post("/websites/{website}/files/write", files::write);
        route.post(
            "/websites/{website}/environment-variables",
            website_settings::store_environment_variable,
        );
        route.post(
            "/environment-variables/{variable}/delete",
            website_settings::destroy_environment_variable,
        );
        route.post(
            "/websites/{website}/runtime-settings",
            website_settings::store_runtime_setting,
        );
        route.post(
            "/runtime-settings/{setting}/delete",
            website_settings::destroy_runtime_setting,
        );

        route.get("/admin", admin::dashboard);
        route.get("/admin/users", admin_users::index);
        route.post("/admin/users", admin_users::store);
        route.post("/admin/users/{user}/update", admin_users::update);
        route.post("/admin/users/{user}/delete", admin_users::destroy);
        route.get("/admin/tenants", admin_tenants::index);
        route.post("/admin/tenants/{tenant}/users", admin_tenants::add_member);
        route.post(
            "/admin/tenants/{tenant}/users/{user}/delete",
            admin_tenants::remove_member,
        );
        route.get("/admin/roles", admin_roles::index);
        route.post("/admin/roles", admin_roles::store);
        route.post("/admin/roles/{role}/update", admin_roles::update);
        route.post("/admin/roles/{role}/delete", admin_roles::destroy);
        route.get("/admin/billing", admin_billing::index);
        route.get("/admin/security", admin_security::index);
        route.post("/admin/security", admin_security::update);
        route.get("/admin/email", admin_email::index);
        route.post("/admin/email", admin_email::update);
        route.post("/admin/email/test", admin_email::send_test);
        route.post("/admin/email/templates/{template}", admin_email::update_template);
        route.post("/admin/email/templates/{template}/reset", admin_email::reset_template);
        route.post("/admin/email/logs/{log}/retry", admin_email::retry_log);
        route.get("/admin/dns", admin_dns::index);
        route.post("/admin/dns/providers", admin_dns::store_provider);
        route.post("/admin/dns/providers/{provider}/update", admin_dns::update_provider);
        route.post("/admin/dns/providers/{provider}/rotate-key", admin_dns::rotate_provider_key);
        route.post("/admin/dns/providers/{provider}/delete", admin_dns::destroy_provider);
        route.post("/admin/plans", admin_billing::store);
        route.post("/admin/plans/{plan}/update", admin_billing::update);
        route.post("/admin/plans/{plan}/delete", admin_billing::destroy);
        route.post("/admin/invoices/{invoice}/pay", admin_billing::pay_invoice);
        route.get("/admin/audit-logs", audit_logs::index);
        route.get("/admin/nodes", nodes::index);
        route.get("/admin/node-jobs", node_jobs::index);
        route.post("/admin/node-jobs", node_jobs::store);
        route.post("/admin/node-jobs/{job}/retry", node_jobs::retry);
        route.get("/admin/monitoring", monitoring::index);
        route.post("/admin/monitoring/alerts/{alert}/resolve", monitoring::resolve);
        route.post("/admin/nodes/{node}/rotate", nodes::rotate);
        route.post("/admin/nodes/{node}/revoke", nodes::revoke);

        route.get("/admin/translations", translations::index);
        route.post("/admin/translations", translations::store);
        route.post("/admin/translations/bulk", translations::store_bulk);
        route.post("/admin/translations/remove", translations::destroy);
        route.post("/admin/translations/locale", translations::save_locale);
        route.post("/admin/translations/locale/delete", translations::destroy_locale);
        route.get("/settings/tokens", api_tokens::index);
        route.post("/settings/tokens", api_tokens::store);
        route.post("/settings/tokens/{token}/revoke", api_tokens::revoke);
        route.get("/confirm-password", security::show_confirm_password);
        route
            .post("/confirm-password", security::confirm_password)
            .middleware(Throttle::per_minute(10));
    });

    route.middleware(RequirePassword::default()).group(|route| {
        route.get("/settings/security", security::show);

        route.post("/settings/two-factor", security::enable);
        route.post("/settings/two-factor/confirm", security::confirm);
        route
            .post(
                "/settings/two-factor/recovery-codes",
                security::regenerate_recovery_codes,
            )
            .middleware(Throttle::per_minute(10));
        route.post("/settings/two-factor/disable", security::disable);

        route
            .post("/settings/password", security::update_password)
            .middleware(Throttle::per_minute(10));
        route
            .post("/settings/other-devices/logout", security::logout_other_devices)
            .middleware(Throttle::per_minute(10));
    });

    route.fallback(async || laravel::abort(404));
}
