# VeeHost Architecture

## 1. Purpose

VeeHost is a hosting control panel in the class of cPanel and DirectAdmin, built for Laravel and modern applications. It does not only show information. It creates and manages real server resources: websites, domains, DNS records, SSL certificates, databases, files, deployments, processes, cron jobs and backups.

## 2. Main Components

VeeHost has two main components:

### 2.1 Control Plane — Laravel Rust

The control plane is the product backend. It is a modular monolith built with Laravel Rust 0.7 (Axum, Tokio, SQLx) on PostgreSQL, with Redis for cache and queues.

Responsibilities:

- Authentication and identity
- Tenants and users
- Roles, permissions and authorization
- Plans and limits
- Node management
- Websites and applications
- Domains and DNS
- SSL certificates
- Database management
- Deployment and migration
- File manager
- Processes and cron
- Backup and restore
- Monitoring and usage
- Billing and audit logs

The control plane is not based on Laravel PHP. PHP is only a hosting runtime for customer applications.

### 2.2 Node Agent — Rust

Each hosting node runs one agent. The agent is a separate Rust binary. It performs the operating system work:

- Website provisioning
- Runtime management
- Nginx adapter
- PHP-FPM adapter for customer sites
- Database provisioning
- File operations
- SSL operations
- Process management
- Deployment
- Backup and restore
- Metrics and health checks

The agent has no general shell. Operations run through a fixed list of validated commands.

### 2.3 Control Plane and Agent Protocol

- HTTPS with mutual TLS
- A separate identity for each node
- Signed jobs with a unique job ID and an idempotency key
- Scope and permission per operation
- Bounded timeout and retry
- Heartbeat and health reports
- Stored result and error for each job
- Agent and control plane version compatibility
- Certificate rotation and revocation

When the connection drops, the agent keeps the current operation safe and synchronizes state after it reconnects. No unnecessary secret goes into a job payload.

## 3. Modules

### Core

Identity, Authentication, Authorization, Users, Tenants, Tenant Members, Roles, Permissions, Plans, Subscriptions, Notifications, Audit Logs, API Management.

### Infrastructure

Servers, Nodes, Node Agent, Node Jobs, Node Health, Resource Monitoring, Infrastructure Discovery, Infrastructure Adoption.

### Hosting

Websites, Applications, Website Environments, Domains, Subdomains, DNS Zones, DNS Records, SSL Certificates, Web Server Configuration, Website Type Management, Runtime Profile Management.

### Operations

File Manager, Deployment, Releases, Rollback, Process Management, Queue Workers, Scheduler, Cron Jobs, Backup, Restore, Logs, Metrics, Resource Quotas.

### Business

Hosting Plans, Billing, Wallet, Invoices, Usage, Resource Limits, Reseller, Suspension, Expiration.

## 4. Website Type and Runtime

`website_type` and `runtime_profile_id` are independent fields. Website Type defines how the site is served and provisioned. Runtime defines which interpreter, service or process runs the site.

| Website Type | Runtime Profile | Web Server Behavior |
| --- | --- | --- |
| `static` | `none` | Nginx serves files directly. No PHP or process. |
| `php` | `php-fpm` with selected version | Nginx sends PHP requests to the PHP-FPM pool of that site only. |
| `laravel` | `php-fpm` with compatible version | Document root is `public/`. Laravel rules, storage link, environment, queue and scheduler as needed. |
| `static-build` | `none` after build | Sources build in a sandbox. The static output is served by Nginx. |
| `process-app` | Node.js, Go, Rust or custom binary | The application runs as a managed process. Nginx is a reverse proxy. |
| `docker-app` | Docker runtime | The container runs with resource and network limits. Nginx or a managed proxy routes traffic. |

Key rules:

1. `none` is an explicit, valid runtime value for `static` and `static-build`. It is not an ambiguous `NULL`.
2. A general PHP website is not a Laravel website. It does not depend on Artisan, Composer or a `public/` directory. Its document root is configurable and validated in preflight.
3. Each site gets its own Unix user and, where possible, its own PHP-FPM pool. Tenants never share a user.
4. Static sites get no PHP-FPM pool, process or database automatically.
5. SPA path fallback (`try_files`) is enabled only when the site is confirmed as an SPA.
6. The document root is limited to the publishable path. `.env`, `.git`, hidden files, backups and private directories are never served. PHP execution in upload directories is blocked by default.
7. Nginx configuration is generated from versioned templates. `nginx -t` runs before reload, and a failed test keeps the current configuration.
8. A change of Website Type or Runtime needs a change plan: compatibility check, backup, provisioning, validation, then cutover. It never deletes files or databases.

## 5. Data Model

PostgreSQL is the main control plane database. Main entities:

- Identity: `users`, `tenants`, `tenant_users`, `roles`, `permissions`, `role_permissions`, `user_roles`, `api_tokens`, `audit_logs`
- Plans and quotas: `plans`, `plan_limits`, `subscriptions`, `invoices`, `payments`, `usage_records`, `quota_assignments`
- Infrastructure: `nodes`, `node_credentials`, `node_capabilities`, `node_heartbeats`, `node_jobs`, `node_job_logs`, `node_metrics`, `node_services`
- Websites: `websites`, `website_environments`, `runtime_profiles`, `website_runtime_settings`, `website_web_server_configs`, `website_environment_variables`, `website_releases`, `website_deployments`, `website_health_checks`, `website_logs`
- Domains and DNS: `domains`, `domain_assignments`, `dns_providers`, `dns_credentials`, `dns_zones`, `dns_records`, `dns_sync_logs`
- SSL: `ssl_certificates`, `ssl_domains`, `ssl_renewals`, `ssl_deployments`
- Databases: `databases`, `database_users`, `database_permissions`, `database_backups`, `database_connections`
- Processes: `processes`, `process_revisions`, `process_events`, `cron_jobs`, `scheduler_events`
- Backup: `backups`, `backup_targets`, `backup_schedules`, `restore_jobs`, `backup_retention_policies`

Tenant-owned records carry ownership checks in every query, API, job and agent operation. Filtering in the UI is not a security boundary.

## 6. Security Architecture

- Mutual TLS between control plane and agents
- RBAC with policies for every protected action
- Tenant isolation with `404` instead of `403` where existence must stay hidden
- CSRF protection and rate limiting on authentication and sensitive routes
- API authentication with personal access tokens and scopes
- Encryption of stored secrets; secrets never appear in logs, job payloads or UI
- Audit logs for sensitive operations
- Signed jobs, job authorization and an agent command allowlist
- Input, path and file name validation
- Password hashing, secure sessions and two-factor authentication
- Backup encryption

## 7. User Interface

- Vue 3, TypeScript, Inertia v3 (Vue adapter), Tailwind CSS v4
- Mobile-first, responsive and RTL-ready
- Customer panel and administrator panel
- The interface text uses translation strings only, is English by default, and can be translated without code changes
- Design based on established design systems and accessible components

## 8. Deployment Phases

| Phase | Scope |
| --- | --- |
| 0 | Repository, toolchain, compatibility spike, discovery |
| 1 | Core platform: control plane, authentication, tenants, RBAC, persistence, node agent, mTLS, heartbeats, jobs, audit, basic monitoring |
| 2 | Hosting core: websites, domains, Nginx and PHP-FPM adapters, PostgreSQL/MySQL/SQLite, file manager, SSL |
| 3 | Deployment and migration: ZIP and Git deployment, build sandbox, releases, rollback, migration wizard |
| 4 | Operations: process manager, workers, scheduler and cron, quotas, logs, monitoring, backup and restore |
| 5 | Hosting business: plans, subscriptions, usage, billing, invoices, email manager, limits, notifications |
| 6 | Multi-node and advanced: scheduling, remote servers, PowerDNS, reseller, advanced security |
