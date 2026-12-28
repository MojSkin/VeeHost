# Database Design

PostgreSQL is the control-plane database. Schema changes are tracked with Laravel Rust migrations in `database/migrations`. This file records the design of the implemented tables. Tables are added here as their modules are built; planned entities from the architecture guide are not listed as implemented.

## Conventions

- Primary keys are `id` (bigint, auto increment).
- All tables have `created_at` and `updated_at` timestamps unless noted.
- Foreign keys use `ON DELETE CASCADE` for join and child tables, and `ON DELETE SET NULL` for optional owners.
- Unique constraints protect natural keys (`users.email`, `nodes.name`, `tenants.slug`, `node_jobs.idempotency_key`).
- Secrets are stored encrypted or hashed, never in plain text.

## Identity and access

| Table | Purpose | Key columns |
| --- | --- | --- |
| `users` | Accounts | `name`, `email` (unique), `password` (bcrypt), `locale`, `two_factor` (encrypted), `email_verified_at` |
| `sessions` | Database sessions | Framework managed |
| `cache`, `jobs` | Cache and queue tables | Framework managed |
| `roles` | Role catalog | `name` (unique), `label`, `description`, `is_system` |
| `permissions` | Permission catalog | `name` (unique), `label`, `group_name` |
| `role_permissions` | Role to permission join | `role_id`, `permission_id` (unique pair) |
| `user_roles` | User to role join | `user_id`, `role_id` (unique pair) |
| `audit_logs` | Audit trail | `user_id`, `actor_name`, `actor_email`, `action`, `description`, `created_at` |
| `translations` | UI translation overrides | `locale`, `key` (unique pair), `value` |

`tenant_user` is the membership join between tenants and users. It carries a `role` column (`owner` or `member`) and a unique constraint on `(tenant_id, user_id)`. Tenant membership management UI and tenant-scoped permissions arrive with the tenant module.

## Infrastructure

### `nodes`

Server nodes that run the agent.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | bigint | Primary key |
| `name` | string, unique | Node name used by the agent (`node-eu-1`) |
| `hostname` | string, nullable | Reported by the agent |
| `ip_address` | string(45), nullable | IPv4 or IPv6 |
| `status` | string(20), index | `pending`, `online`, `offline` |
| `last_seen_at` | timestamp, nullable | Updated by a verified heartbeat |

Node secrets are **not** stored on this table. They live in `node_credentials`.

### `node_credentials`

Independent credentials for each node, with rotation and revocation.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | bigint | Primary key |
| `node_id` | bigint FK -> `nodes.id` | Cascade on delete |
| `kind` | string(30), index | `bootstrap_token` or `signing_key` |
| `name` | string, nullable | Human label |
| `secret_hash` | text, nullable | bcrypt hash of a bootstrap token |
| `public_key` | text, nullable | Base64 Ed25519 public key of the agent |
| `fingerprint` | string(64), index, nullable | SHA-256 of `public_key`; reserved for client certificate binding |
| `status` | string(20), index | `active` or `revoked` |
| `expires_at` | timestamp, nullable | Reserved for expiring credentials |
| `revoked_at` | timestamp, nullable | Set when revoked |
| `last_used_at` | timestamp, nullable | Updated on each verified signed request |

### `node_heartbeats`

Health reports sent by agents. Each verified heartbeat inserts one row.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | bigint | Primary key |
| `node_id` | bigint FK -> `nodes.id` | Cascade on delete |
| `agent_version` | string(32) | Agent version string |
| `protocol_version` | integer | Protocol version of the agent |
| `status` | string(20) | Reported status (`online`) |
| `metadata` | text, nullable | JSON with reported hostname and IP address |
| `received_at` | timestamp, index | Server receive time |

### `node_jobs`

Work queued for a node.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | bigint | Primary key |
| `node_id` | bigint FK -> `nodes.id` | Cascade on delete |
| `kind` | string(100) | Must be in `veehost-protocol::JOB_KINDS` to be claimed |
| `payload` | text, nullable | JSON input; never holds secrets |
| `output` | text, nullable | Result reported by the agent |
| `error` | text, nullable | Last error reported by the agent |
| `idempotency_key` | string(64), unique, nullable | Stable key for all attempts of the job |
| `signature` | text, nullable | Control-plane Ed25519 signature of the claimed job |
| `status` | string(20), index | `pending`, `running`, `completed`, `failed` |
| `attempts` | integer, default 0 | Number of claims so far |
| `max_attempts` | integer, default 3 | Retry limit before the job fails |
| `available_at` | timestamp, nullable | Earliest time for the next claim |
| `completed_at` | timestamp, nullable | Set when the job reaches `completed` or final `failed` |

### `node_job_logs`

Log lines for each job, written by completion reports.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | bigint | Primary key |
| `node_job_id` | bigint FK -> `node_jobs.id` | Cascade on delete |
| `level` | string(10) | `info`, `warn` or `error` |
| `message` | text | Log text, bounded by the API |
| `created_at` | timestamp, nullable | Creation time |

## Tenants

| Table | Purpose | Key columns |
| --- | --- | --- |
| `tenants` | Customer tenants | `name`, `slug` (unique), `owner_id` (FK -> `users.id`, null on delete), `status` (`active`) |
| `tenant_user` | Tenant membership | `tenant_id`, `user_id` (unique pair), `role` (`owner` or `member`) |

## Planned infrastructure tables

These tables are named in the architecture guide and are added when their features are implemented:

- `node_capabilities`: per-node capability and scope declarations used for job authorization.
- `node_metrics`, `node_services`: resource metrics and service health for monitoring.

## Migration list

| Migration | Content |
| --- | --- |
| `0001_01_01_000000_create_users_table` | Users |
| `0001_01_01_000001_create_sessions_table` | Sessions |
| `0001_01_01_000002_create_cache_table` | Cache |
| `0001_01_01_000003_create_jobs_table` | Queue jobs |
| `2026_12_28_000001_create_translations_table` | Translation overrides |
| `2026_12_28_000002_create_roles_table` | Roles |
| `2026_12_28_000003_create_permissions_table` | Permissions |
| `2026_12_28_000004_create_role_permissions_table` | Role permissions |
| `2026_12_28_000005_create_user_roles_table` | User roles |
| `2026_12_28_000006_add_two_factor_to_users_table` | Two-factor columns |
| `2026_12_28_000007_add_locale_to_users_table` | User locale |
| `2026_12_28_000008_create_audit_logs_table` | Audit logs |
| `2026_12_28_000009_create_nodes_table` | Nodes |
| `2026_12_28_000010_create_tenants_table` | Tenants |
| `2026_12_28_000011_create_tenant_user_table` | Tenant members |
| `2026_12_28_000012_create_node_jobs_table` | Node jobs |
| `2026_12_28_000013_add_agent_columns_to_nodes_and_node_jobs` | Job output column |
| `2026_12_28_000014_harden_node_agent_protocol` | `node_credentials`, `node_heartbeats`, `node_job_logs`, job signing columns, drops `nodes.token_hash` |
