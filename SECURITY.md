# Security

This file records the security controls that are implemented in VeeHost today and the controls that are still planned. Only implemented items are listed as controls; each gap has a concrete next step.

## Implemented

### Authentication and sessions

- Password hashing with bcrypt through Laravel Rust (`laravel::hash`), configurable cost with `BCRYPT_ROUNDS`.
- Session authentication with session regeneration on login, remember-me tokens, password confirmation for sensitive settings, and rate limiting on login, registration, password reset and security actions.
- Two-factor authentication with TOTP and single-use recovery codes; recovery codes and the TOTP secret are stored encrypted.
- Password reset and email verification flows with throttled routes.

### Authorization

- Role-based access control with `roles`, `permissions`, `role_permissions` and `user_roles`.
- Permission checks run in every handler through `support::access::authorize`; UI visibility is not a security boundary.
- Admin access is controlled by the `admin.access` permission, not by the role name.

### CSRF and input validation

- Inertia and form routes use Laravel Rust CSRF protection.
- Every form and query input is validated with the framework validator; node API bodies are validated for length, format, allowlisted status values and size limits (output and logs).
- Node API rejects malformed JSON with `400` and invalid fields with `422`.

### Node agent security

- No general shell on the agent. It executes only job kinds listed in `veehost-protocol::JOB_KINDS`.
- Independent credential per node in `node_credentials`.
- Bootstrap tokens are 48 random characters from the operating system generator and stored as bcrypt hashes. They are single use: enrollment revokes them.
- After enrollment, every agent request is signed with a per-node Ed25519 private key held only on the node. Requests include a timestamp (300-second window) and a single-use nonce (10-minute cache), which blocks replay and tampering.
- The control plane signs every job with its Ed25519 key (`AGENT_SIGNING_KEY`). The agent verifies the signature before running the job and rejects tampered jobs.
- Each job has a unique id and an idempotency key. Repeated completion reports are idempotent, and failed jobs retry only up to `max_attempts` (default 3).
- Agent and control-plane protocol versions are checked (`426` on mismatch).
- Credential rotation and revocation: `veehost:rotate-node-token <node>` and `veehost:revoke-node-credentials <node>` revoke active credentials immediately.
- Agent key files are written with mode `0600` on Unix.
- SSL job payloads never carry keys or passwords. Database user creation and password rotation send the password to the database tool on standard input; secrets never appear in job arguments, logs, output or audit descriptions. Agent tokens are printed once on the console and hashed at rest.

### Secrets and audit

- Secrets in the database use the application `APP_KEY` encryption (`laravel::crypt::Encrypted`).
- Audit log entries copy the actor name and email so records stay readable after account changes.
- Sensitive actions record audit events: authentication, security changes, translation changes, node registration, enrollment and credential rotation.
- `.env` is not committed; `.env.example` lists required variables with placeholders only.

### Transport and deployment

- Production node API traffic must use HTTPS with mutual TLS at the reverse proxy. See `DEPLOYMENT.md` for the Nginx server block that requires agent client certificates issued by the VeeHost Node CA for `/api/node/`.
- API routes never trust client-supplied proxy headers.

## Planned / not implemented yet

| Control | Status | Next step |
| --- | --- | --- |
| Application-level binding of the TLS client certificate fingerprint | Not implemented | The Laravel Rust request type does not expose the TLS peer certificate. After the proxy enforces mTLS, add a trusted-proxy header check (only from the local proxy address) that matches `node_credentials.fingerprint`, and add certificate issuance to enrollment. |
| Certificate rotation and revocation automation | Partial | Credentials can be rotated and revoked now. Automated certificate renewal and CRL/OCSP handling arrive with the per-node PKI. |
| Super administrator role | Planned | A protected `super_admin` role and its seeder entry arrive with the admin panel work. |
| Signed job timeouts and lease expiry | Partial | Jobs retry up to `max_attempts`. A lease timeout that returns stale `running` jobs to `pending` is the next step. |
| Tenant isolation on tenant-owned resources | Planned | Tenant-scoped resources (websites, domains, databases) arrive in Phase 2 with ownership checks in every query, API and job. |
| API tokens with scopes | Planned | Personal access tokens for the public API. |
| Backup encryption | Planned | Backup module in Phase 4. |
