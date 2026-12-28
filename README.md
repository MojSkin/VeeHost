# VeeHost

VeeHost is a hosting control plane for managed hosting and remote server management. It manages real server resources: websites, domains and DNS, SSL certificates, databases, files, deployments, processes, cron jobs, backups and monitoring, for static sites, PHP and Laravel applications, single-page applications, process-based applications and Docker applications.

The control plane is built with [Laravel Rust](https://laravel.com/rust) on Axum and Tokio, stores its data in PostgreSQL and uses Redis for cache and queues. The frontend is Vue 3, TypeScript, Inertia and Tailwind CSS.

The product domain is `veehost.ir`.

## Requirements

- Rust 1.99 or later
- Node.js 22.18+, 24.11+ or 26+
- PostgreSQL 17 or later
- Laravel CLI (`https://laravel.com/rust/docs/installation`)
- Git

## Local development

```shell
cp .env.example .env
laravel migrate
laravel dev
```

`laravel dev` starts the application, a queue worker and Vite together. The application is served at `http://127.0.0.1:8000`.

## Commands

| Task | Command |
| --- | --- |
| Run application, queue worker and Vite | `laravel dev` |
| Run a console command | `laravel <command>` |
| List console commands | `laravel list` |
| Run tests | `cargo test` |
| Lint Rust | `cargo clippy --all-targets` |
| Check Rust formatting | `cargo fmt --check` |
| Typecheck frontend | `npm run types:check` |
| Lint and format frontend | `npm run check` |
| Build frontend assets | `npm run build` |
| Run the discovery tool | `cargo run --manifest-path tools/veehost-discovery/Cargo.toml` |
| Test the discovery tool | `cargo test --manifest-path tools/veehost-discovery/Cargo.toml` |
| Run the node agent | `cargo run --manifest-path tools/veehost-agent/Cargo.toml -- --help` |
| Test the node agent | `cargo test --manifest-path tools/veehost-agent/Cargo.toml` |

## Branching and releases

- `main` holds the latest approved release. Only approved releases are merged here.
- `development` is the integration branch. It is always the most up-to-date branch.
- `release-v<version>` branches hold an approved version, for example `release-v0`.
- Every change is made on its own branch, created from `development`.
- Pull requests are opened against `development` only.

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — system architecture and modules
- [LARAVEL_RUST_COMPATIBILITY.md](LARAVEL_RUST_COMPATIBILITY.md) — framework version, verified capabilities and limits
- [SERVER_DISCOVERY.md](SERVER_DISCOVERY.md) — read-only server discovery tool
- [NODE_AGENT.md](NODE_AGENT.md) — node agent, registration, API and job kinds
- [CHANGELOG.md](CHANGELOG.md) — release history

## License

VeeHost is released under the MIT license. See [LICENSE.md](LICENSE.md).
