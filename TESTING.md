# Testing

Tests run against a real PostgreSQL database. Feature tests refresh the database for each test and run the `roles` seeder automatically.

## Requirements

- Rust toolchain from `rust-toolchain` / Cargo (`cargo test`)
- Node.js 22.18+, 24.11+ or 26+
- PostgreSQL 17 or later running locally
- Laravel CLI for local migrations and console commands

## Commands

| Scope | Command |
| --- | --- |
| Control plane tests | `cargo test` |
| Control plane formatting | `cargo fmt --check` |
| Control plane lint | `cargo clippy --all-targets -- -D warnings` |
| Frontend typecheck | `npm run types:check` |
| Frontend lint and format | `npm run check` |
| Frontend build | `npm run build` |
| Protocol crate | `cd tools/veehost-protocol && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| Node agent | `cd tools/veehost-agent && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| Discovery tool | `cd tools/veehost-discovery && cargo test` |

## Test suites

| File | Covers |
| --- | --- |
| `tests/welcome.rs` | Welcome page and version endpoint |
| `tests/api.rs` | API route basics |
| `tests/auth.rs` | Registration, login, logout, guest redirects |
| `tests/auth_security.rs` | Password reset and confirmation, two-factor, sessions, password change |
| `tests/rbac.rs` | Role seeder idempotency, admin access through permissions |
| `tests/admin_users.rs` | Users admin list, search, pagination |
| `tests/audit.rs` | Audit recording and audit log page |
| `tests/localization.rs` | Locale resolution, translations, overrides |
| `tests/infrastructure.rs` | Nodes, tenants, node jobs, infrastructure permissions, super administrator role |
| `tests/node_api.rs` | Agent enrollment, signed heartbeat, nonce replay, timestamp window, version check, job claim and signature, idempotent completion, retry limit, credential revocation |

Unit tests live next to the code:

- `tools/veehost-protocol/src/lib.rs`: signature round trip, key handling, allowlist.
- `tools/veehost-agent/src/main.rs`: argument parsing, allowlisted execution, tampered job signature rejection.

## Node API test setup

`src/testing.rs` sets `AGENT_SIGNING_KEY` to a fixed test seed. `tests/node_api.rs` uses the matching test seed to verify job signatures. Each test creates a node with a bootstrap token, enrolls an agent keypair through the API, and signs requests with the shared crate helpers.

## CI

GitHub Actions runs on every pull request to `development`:

- `Rust`: formatting, clippy, control-plane tests against PostgreSQL
- `Frontend`: typecheck, lint/format, build
- `Agent protocol`: formatting, clippy and tests for `tools/veehost-protocol`
- `Node agent`: formatting, clippy and tests for `tools/veehost-agent`
- `Discovery tool`: tests for `tools/veehost-discovery`
