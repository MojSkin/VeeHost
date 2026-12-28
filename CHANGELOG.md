# Changelog

All notable changes to VeeHost are recorded in this file. Versions follow semantic versioning.

## [Unreleased]

### Added

- Phase 1 core data model: `nodes`, `tenants`, `tenant_user` and `node_jobs` tables with `Node`, `Tenant` and `NodeJob` models
- Infrastructure permissions `nodes.view`, `nodes.manage`, `tenants.view` and `tenants.manage`
- Node agent protocol v1 in the shared crate `tools/veehost-protocol`: enrollment, signed heartbeat, job claim and completion, error codes and job allowlist
- `node_credentials`, `node_heartbeats` and `node_job_logs` tables; job `idempotency_key`, `signature`, `error` and `max_attempts` columns
- Console commands `veehost:register-node`, `veehost:agent-key`, `veehost:rotate-node-token` and `veehost:revoke-node-credentials`
- Per-node Ed25519 request signing, single-use nonces, timestamp window, protocol version check, signed jobs verified by the agent, idempotent completion and limited retries
- `veehost-agent` enrollment with `--token` and local key file, heartbeat, job verification and allowlisted `noop.ping` execution
- Documentation: `AGENT_PROTOCOL.md`, `SECURITY.md`, `DATABASE_DESIGN.md`, `TESTING.md`, `DEPLOYMENT.md`; `NODE_AGENT.md` replaced by `AGENT_PROTOCOL.md`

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
