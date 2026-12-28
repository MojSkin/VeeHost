# Changelog

All notable changes to VeeHost are recorded in this file. Versions follow semantic versioning.

## [Unreleased]

### Added

- Phase 1 core data model: `nodes`, `tenants`, `tenant_user` and `node_jobs` tables with `Node`, `Tenant` and `NodeJob` models
- Infrastructure permissions `nodes.view`, `nodes.manage`, `tenants.view` and `tenants.manage`
- Node agent protocol: heartbeat, job claim and job completion endpoints under `/api/node`, hashed agent tokens, and the `veehost:register-node` console command
- `veehost-agent` binary that sends heartbeats and runs allowlisted job kinds (`noop.ping`)

### Changed

- Frontend moved from React to Vue 3 with the Inertia Vue 3 adapter; all pages, layouts and components are single-file Vue components and React dependencies are removed

## [0.0.0] - 2026-12-28

First approved baseline.

### Added

- Laravel Rust application skeleton (`laravel-rust` 0.7.0) with PostgreSQL, Redis, database sessions, cache and queue configuration
- React, TypeScript, Inertia v3, Tailwind CSS v4 and Vite Plus frontend
- Default Laravel Rust welcome page at `/`, version route at `/api/version` and health check at `/up`
- Skeleton migrations for `users`, `sessions`, `cache` and `jobs`
- Project documentation: README, architecture overview, Laravel Rust compatibility report, changelog
- Branch layout: `main` (approved releases), `development` (integration), `release-v0` (version branch)
