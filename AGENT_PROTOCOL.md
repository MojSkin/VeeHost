# Node Agent Protocol

This document is the contract between the control plane and `veehost-agent`. The schema, allowlisted job kinds, canonical signing inputs and signature helpers live in the shared crate `tools/veehost-protocol`; the control plane and the agent both depend on it, so the two sides cannot drift apart.

## Protocol version

- Current protocol version: `1`. The agent package version is `1.x`.
- The agent sends its version (`agent_version`, for example `1.0.0`) in every request.
- The control plane checks the major version: the agent major version must equal the protocol version. An agent with another major version receives `426 Upgrade Required`.
- Enrollment and claim responses carry `protocol_version`. The agent refuses to continue if the value does not match its own version.

## Identity and credentials

Each node has its own credentials in `node_credentials`. A node never shares a credential with another node. Credential kinds:

| Kind | Purpose | Stored secret |
| --- | --- | --- |
| `bootstrap_token` | One-time token from `veehost:register-node` or `veehost:rotate-node-token` | bcrypt hash in `secret_hash` |
| `signing_key` | Ed25519 public key the agent proves its identity with after enrollment | public key in `public_key`, SHA-256 fingerprint in `fingerprint` |

Credential lifecycle:

1. `laravel veehost:register-node <name> [--hostname ...] [--ip-address ...]` creates the node with status `pending` and prints a 48-character random bootstrap token once.
2. The agent generates an Ed25519 keypair on first start and calls `POST /api/node/enroll` with the token and its public key.
3. The control plane checks the token against the active `bootstrap_token` hash, revokes the token, and stores the public key as an active `signing_key` for that node. A node with an active signing key returns `409 Conflict`; rotate the token first.
4. Every later request is signed with the agent private key. The control plane verifies the signature against the active `signing_key`.
5. `laravel veehost:rotate-node-token <name>` revokes every active credential of the node and prints a new one-time bootstrap token for enrolling a new agent.
6. `laravel veehost:revoke-node-credentials <name>` revokes every active credential without issuing a new token. The agent is rejected with `401` from the next request.

The agent never sends the bootstrap token after enrollment. No private key or token is logged.

## Signed requests

All node API requests are JSON `POST` requests to `/api`:

| Route | Request type (`veehost-protocol`) | Response |
| --- | --- | --- |
| `POST /api/node/enroll` | `EnrollRequest` | `EnrollResponse` |
| `POST /api/node/heartbeat` | `HeartbeatRequest` | `HeartbeatResponse` |
| `POST /api/node/jobs/claim` | `ClaimRequest` | `ClaimResponse` |
| `POST /api/node/jobs/complete` | `CompleteJobRequest` | `CompleteJobResponse` |

Every request except enrollment carries `node`, `timestamp` (Unix seconds), `nonce` (16 to 64 characters), `agent_version` and `signature` (base64 Ed25519). The signature covers a canonical text built from **every business field of the request**, so changing any field invalidates the signature:

- `heartbeat_signing_input(node, timestamp, nonce, agent_version, hostname, ip_address)`
- `claim_signing_input(node, timestamp, nonce, agent_version)`
- `complete_signing_input(node, timestamp, nonce, agent_version, job_id, idempotency_key, status, output, error, logs)`

The canonical builders hash `output`, `error` and `logs` so arbitrary text stays unambiguous.

Server checks for signed requests:

1. Agent protocol version compatibility (`426` on mismatch).
2. `timestamp` within `CLOCK_SKEW_SECONDS` (300 seconds) of server time.
3. Node exists and has an active `signing_key` credential.
4. Ed25519 signature matches the canonical message (`401` otherwise).
5. `nonce` is used only once. The nonce is stored in the cache for 10 minutes; a repeated nonce returns `401`.
6. `last_used_at` of the credential is updated.

## Enrollment

`EnrollRequest`: `node`, `token`, `public_key` (base64 Ed25519, 32 bytes), `agent_version`.

`EnrollResponse`: `protocol_version`, `signing_public_key` (control-plane Ed25519 public key the agent verifies jobs with), `heartbeat_interval_seconds` (30).

Errors: `401` for unknown node or wrong token, `422` for an invalid public key or node name, `426` for an unsupported agent version, `409` when the node already has an active signing key.

## Heartbeat and health report

`HeartbeatRequest`: auth fields plus optional `hostname` and `ip_address`.

The control plane sets the node status to `online`, updates `last_seen_at`, stores a submitted hostname or IP address, and records a row in `node_heartbeats` with `agent_version`, `protocol_version`, `status`, metadata and `received_at`.

## Job queue

### Queue and signing

`node_jobs` rows carry:

- `kind`: one of `JOB_KINDS` in `veehost-protocol`.
- `payload`: JSON text or NULL.
- `idempotency_key`: unique per job. Used for all retry attempts of that job.
- `attempts`, `max_attempts` (default 3), `status` (`pending`, `running`, `completed`, `failed`).
- `signature`, `output`, `error`, `available_at`, `completed_at`.

When the agent claims a job, the control plane signs `job_signing_input(job_id, idempotency_key, kind, payload)` with the control-plane Ed25519 key (`AGENT_SIGNING_KEY`) and returns it as `job.signature`. The agent verifies the signature with `signing_public_key` from enrollment **before** it runs the job. A job with an invalid signature is reported as `failed` and is not executed.

### Allowed operations

The agent has no general shell. It runs only job kinds listed in `JOB_KINDS`; unknown kinds are not handed to agents and are reported as `failed` if they reach `execute`.

Current kinds:

| Kind | Result |
| --- | --- |
| `noop.ping` | `completed`, output `{"pong":true}`, one `info` log |
| `nginx.apply_site` | writes and validates an Nginx site config, then reloads Nginx |
| `php_fpm.apply_pool` | writes and validates a PHP-FPM pool config |
| `ssl.issue` | validates `domain` and optional `provider`, then runs `certbot certonly --nginx -d <domain> --non-interactive --agree-tos --keep-until-expiring` |
| `ssl.renew` | validates `domain`, then runs `certbot renew --cert-name <domain> --non-interactive` |
| `database.create` | validates `engine`, `name` and optional `charset`, then creates a PostgreSQL or MySQL database |
| `database.delete` | validates `engine` and `name`, then drops the database when it exists |
| `database_user.create` | validates `engine`, `username`, optional `host` and optional `password`, then creates the role or MySQL user |
| `database_user.delete` | validates `engine`, `username` and optional `host`, then drops the role or MySQL user when it exists |
| `database_user.rotate_password` | validates `engine`, `username`, optional `host` and required `password`, then runs `ALTER ROLE ... WITH PASSWORD` or `ALTER USER ... IDENTIFIED BY` |
| `database_grant.add` | validates `engine`, `database`, `username`, optional `host` and `privilege` (`all`, `read` or `write`), then grants access |
| `database_grant.revoke` | validates the same fields as `database_grant.add`, then revokes the grant |
| `database_sqlite.create` | validates `path`, creates the `.sqlite` file and parent directories under `VEEHOST_SQLITE_ROOT`, and keeps an existing file unchanged |

The SSL jobs use `VEEHOST_CERTBOT_BIN` when set, or `certbot` by default. The payload never carries keys or passwords. Job logs record only the domain and kind.

The PostgreSQL and MySQL jobs use `VEEHOST_PSQL_BIN` (default `psql`) and `VEEHOST_MYSQL_BIN` (default `mysql`). SQL is sent to the database tool on standard input, never as command arguments. Payload fields: `engine` (`postgresql` or `mysql`), `name` (or `database`), `username`, `host`, `privilege` and `charset`. A `database_user.create` payload can carry `password` so the agent can create the matching role, and `database_user.rotate_password` requires it so the agent can change the password; the password is not written to job output or logs. `database_sqlite.create` accepts `path` and uses `VEEHOST_SQLITE_ROOT` (default `/home/veehost/tenants`) as its allowed root.

### Claim

`POST /api/node/jobs/claim` claims the oldest `pending` job of the node whose kind is in `JOB_KINDS`:

- If `attempts >= max_attempts`, the job is marked `failed` with `Maximum attempts reached.` and the next job is checked.
- Otherwise `attempts` is incremented, the status becomes `running`, and the signed `JobDescriptor` is returned.
- If there is no work, the response is `{ "protocol_version": 1, "job": null }`.

### Complete, retry and idempotency

`CompleteJobRequest`: auth fields plus `job_id`, `idempotency_key`, `status` (`completed` or `failed`), optional `output`, optional `error`, and `logs` (up to 50 entries, each `level` in `info`, `warn`, `error`, message up to 2 KB; `output` and `error` up to 64 KB).

- A node can complete only its own jobs (`404` otherwise).
- The `idempotency_key` must match the key of the job (`409` otherwise).
- Repeating a report for a job that is already `completed` or `failed` returns success and changes nothing (idempotent).
- `completed` stores `output`, sets `completed_at`, and marks the job `completed`.
- `failed` stores `error`. If `attempts < max_attempts`, the job returns to `pending` (response `will_retry: true`). After the last allowed attempt it becomes `failed` with `completed_at`.
- Every report appends the submitted log entries and a final result entry to `node_job_logs`.
- When an `ssl.issue` or `ssl.renew` job finishes, the control plane updates the certificate and the related `ssl_deployments` or `ssl_renewals` row. A completed job marks the certificate `issued` with a 90-day expiry. A final failure marks the certificate `failed`. A retry keeps the certificate `pending`.
- When a `database.create`, `database_sqlite.create`, `database_user.create` or `database_user.rotate_password` job finishes, the control plane updates the `databases.status` or `database_users.status` row. A completed job marks it `active`, a final failure marks it `failed`, and a retry keeps it `pending`.

## Transport and mutual TLS

The control plane API is served behind TLS. In production, node API traffic must use HTTPS with mutual TLS:

- Nginx presents the server certificate for the panel domain.
- Nginx verifies the agent client certificate against the VeeHost Node CA (`ssl_verify_client on` for `/api/node/`).
- Nginx forwards only verified requests to the control plane and strips any client-supplied certificate headers.

See `DEPLOYMENT.md` for the Nginx server block and the agent systemd unit. The agent authenticates each request with its Ed25519 signature, so a stolen token alone cannot issue requests after enrollment, and a revoked credential stops working immediately.

## Known limitation

The Laravel Rust request type does not expose the TLS client certificate to the application. Client certificate verification therefore happens at the Nginx proxy layer, and the control plane identifies nodes by signed requests. Binding the Nginx `ssl_client_s_client_certificate` value to `node_credentials.fingerprint` inside the application is a documented next step; the `fingerprint` column and the certificate rotation flow (`veehost:rotate-node-token`) are ready for it.

## Running the agent

```shell
cargo run --manifest-path tools/veehost-agent/Cargo.toml -- \
  --server https://panel.veehost.ir \
  --node node-eu-1 \
  --token <bootstrap-token>
```

| Option | Effect |
| --- | --- |
| `--server <url>` | Base URL of the control plane. Required. |
| `--node <name>` | Node name from `veehost:register-node`. Required. |
| `--token <token>` | One-time bootstrap token. Needed only on first start (enrollment). |
| `--key-file <path>` | File for the agent key and server public key. Default `veehost-agent.key`. Created with mode `0600` on Unix. |
| `--interval <seconds>` | Seconds between cycles. Default `30`. |
| `--once` | Run one heartbeat and job cycle, then exit. |
| `-h`, `--help`, `--version` | Print usage or the agent version. |

Each cycle sends a heartbeat, then claims and runs up to 10 pending jobs.

## Control-plane configuration

`AGENT_SIGNING_KEY` is a base64 32-byte Ed25519 seed. Generate one with:

```shell
laravel veehost:agent-key
```

Set it in `.env` or in the process environment. If it is missing or invalid, enrollment and job claim return `500`.

## Error codes

| Status | Meaning |
| --- | --- |
| `400` | Body is missing or not JSON |
| `401` | Unknown node, invalid token or signature, stale timestamp, reused nonce, no active credential |
| `404` | Job not found for this node |
| `409` | Node already enrolled, or idempotency key mismatch |
| `422` | Invalid field, public key, agent version format, status, or oversized output/logs |
| `426` | Unsupported agent protocol version |
| `500` | `AGENT_SIGNING_KEY` is missing or invalid |
