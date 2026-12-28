# Changelog

All notable changes to VeeHost are recorded in this file. Versions follow semantic versioning.

## [0.0.0] - 2026-12-28

First approved baseline.

### Added

- Laravel Rust application skeleton (`laravel-rust` 0.7.0) with PostgreSQL, Redis, database sessions, cache and queue configuration
- React, TypeScript, Inertia v3, Tailwind CSS v4 and Vite Plus frontend
- Default Laravel Rust welcome page at `/`, version route at `/api/version` and health check at `/up`
- Skeleton migrations for `users`, `sessions`, `cache` and `jobs`
- Project documentation: README, architecture overview, Laravel Rust compatibility report, changelog
- Branch layout: `main` (approved releases), `development` (integration), `release-v0` (version branch)
