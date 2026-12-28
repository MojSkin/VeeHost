# Laravel Rust Compatibility Report

This document records the verified framework version, toolchain and the result of the technical spike for VeeHost. It is updated when the framework or a dependency changes.

## 1. Framework and Toolchain

| Item | Value |
| --- | --- |
| Framework | `laravel-rust` 0.7.0 (beta) |
| Runtime | Axum, Tokio, SQLx |
| Rust | 1.99 or later (installed: 1.101.0, stable, `x86_64-pc-windows-msvc`) |
| Frontend build | Vite Plus 1.8.0, `@inertiajs/vue3` 3.12, `@inertiajs/vite` 3.11, Tailwind CSS 4.3, Vue 3.5, `@vitejs/plugin-vue` 6.1, `vue-tsc` 3.3, TypeScript 5.9 |
| Node.js | 26.15.1 (skeleton requires `^22.18.0 \|\| ^24.11.0 \|\| >=26.0.0`) |
| Database | PostgreSQL (`database-postgres` Cargo feature) |
| Cache and queue | Redis (`redis` feature), database queue driver |
| Laravel CLI | 0.5.5 (`laravel new --rust`, `laravel dev`, `laravel migrate`, `laravel <command>`) |
| Application skeleton | `laravel-rust-skeleton` as delivered by `laravel new --rust` |

The framework is in beta. Releases before 1.0 can include breaking changes. Upgrade guides ship with the crate at `~/.cargo/registry/src/*/laravel-rust-0.7.0/UPGRADE.md`.

## 2. Verified Capabilities

Each item below is available in the installed version and is used by the skeleton or documented by the bundled framework docs (`~/.cargo/registry/src/*/laravel-rust-0.7.0/docs/`):

| Capability | Status | Notes |
| --- | --- | --- |
| Routing and route groups | Verified | `src/routes/web.rs`, `api.rs`, `channels.rs`; health route `/up` |
| Handlers and middleware | Verified | Handler arguments, `#[middleware]` functions, `HandleInertiaRequests` |
| Validation | Verified | `Valid<T>`, `#[laravel::input]`, `#[validate(...)]`, `Query<T>` |
| Models and queries | Verified | `#[model]`, typed columns, `create!`, `update!`, factories |
| Migrations | Verified | Rust migrations in `database/migrations/`, compiled into the binary; forward-only, no down migrations |
| Sessions | Verified | `SESSION_DRIVER=database`, session table in skeleton migrations |
| Cache | Verified | `CACHE_STORE=database` or Redis |
| Queues | Verified | `QUEUE_CONNECTION=database` or Redis; `laravel dev` starts a worker |
| Scheduling | Verified | `#[schedule::tasks]` in `src/console/mod.rs` |
| Authentication | Verified | Session guard `auth.session::<model::Users<User>>()`, `Authenticatable` derive, `auth.attempt`, remember-me, password confirmation |
| Two-factor authentication | Verified | Built-in; needs `two_factor` column and `Encrypted<TwoFactorCredentials>` |
| Personal access tokens | Verified | `auth.tokens()`, `laravel::auth::tokens_table!()` |
| Authorization | Verified | Policies from `#[policy]` blocks beside the model, `user.authorize(...)`, `#[validate(authorize(...))]` |
| Localization | Verified | JSON files in `lang/<locale>.json`, `lang::get!`, `lang::choice!`, `lang::set_locale`, `request.preferred_locale()`, `laravel lang:publish <locale>` |
| Inertia + Vue 3 | Verified | Skeleton ships React; VeeHost uses the official Inertia Vue 3 adapter instead: `inertia::render`, `props!`, error page, `Head`, `Link`, `Form`, `usePage`, `router`; type checked with `vue-tsc` and built with Vite Plus |
| Email and notifications | Verified | Mailers via env (`MAIL_MAILER`), queueable mail and notifications with recipient locale |
| Redis | Verified | `redis` Cargo feature enabled |
| SQS and S3 | Available | Cargo features enabled in the skeleton; not used yet |

## 3. Decisions

1. **Frontend stack**: the official Laravel Rust skeleton ships Inertia + React + TypeScript + Tailwind + Vite Plus. VeeHost uses Vue 3 with the official Inertia Vue 3 adapter (`@inertiajs/vue3`), `@vitejs/plugin-vue` and `vue-tsc` instead. The backend is unchanged: Inertia page names and props are the same. The page resolver is provided by `@inertiajs/vite`, and `resources/views/app.html` loads `resources/js/app.ts` and the page `.vue` file.
2. **Roles and permissions**: the framework has policies and gates, but no first-party role and permission tables. VeeHost stores roles and permissions in its own tables (`roles`, `permissions`, `role_permissions`, `user_roles`) and checks them in policies. No third-party Laravel PHP package is used.
3. **Migrations**: migrations are forward-only. A failed or changed migration is corrected with a new forward migration, never by editing a migration that has already run in a shared environment.
4. **Translation strings**: framework strings come from `lang/<locale>.json` and `laravel lang:publish`. Application strings use the same JSON mechanism. Database overrides allow administrators to change any string from the panel without code changes.
5. **Laravel PHP packages are incompatible**: no Composer package, service provider or Laravel PHP helper is used in the control plane.
6. **Windows development, Linux production**: the development machine runs Windows 11 with MSVC Build Tools. Production nodes run Ubuntu Server. No code path depends on the development operating system.

## 4. Known Limits

| Limit | Effect | Handling |
| --- | --- | --- |
| Framework is beta (0.7) | APIs can change between minor versions | Read the bundled `UPGRADE.md` before every upgrade; pin the minor version in `Cargo.toml` |
| No down migrations | A migration cannot be rolled back inside the framework | Back up before migration in shared environments; use forward fixes |
| No built-in RBAC package | Roles and permissions must be built | Own tables and policies; covered by feature tests |
| No built-in RTL helper | Direction must be set by the frontend | `lang::locale()` and locale metadata drive `<html dir>` and Tailwind logical properties |
| `users` table from skeleton has no locale, role or 2FA columns | Needed for localization, RBAC and 2FA | Added with forward migrations |
| Translation files load at startup | Editing `lang/*.json` needs a restart | Database overrides are read per request and need no restart |

## 5. Spike Result

The spike for Phase 0 is the application creation itself:

- `laravel new VeeHost --rust` created the application, generated `APP_KEY`, installed npm dependencies and compiled the binary (Rust build: about 205 seconds on the development machine).
- The skeleton includes `users`, `sessions`, `cache` and `jobs` migrations.
- Default routes: `/` renders the Inertia `Welcome` page, `/api/version` returns the framework version, `/up` is the health check.
- Tests in `tests/` cover the welcome page and the version route. They need a reachable PostgreSQL database (`DATABASE_URL`).

End-to-end verification of login, session, API, job and persistence is part of Phase 1.
