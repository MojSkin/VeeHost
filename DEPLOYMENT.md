# Deployment

This file covers the first deployment layout on the current VPS: one control plane, one hosting node running `veehost-agent`, PostgreSQL and Redis for the control plane, and HTTPS with mutual TLS for the node API.

The architecture keeps the control plane in an independent directory so it can move to its own VPS later without changing the agent protocol.

## Control plane

| Item | Requirement |
| --- | --- |
| Directory | Independent control-plane path (`/home/veehost/control-plane`) |
| Database | PostgreSQL database dedicated to the control plane, separate from customer databases |
| Redis | Dedicated namespace and queue for the control plane |
| Nginx | Independent server block, no edits to existing site blocks |
| TLS | Certificate for the panel domain, for example `panel.veehost.ir` |
| Ports | No overlap with existing services; check with the discovery tool before choosing ports |

### Environment

Required variables beyond the default Laravel Rust set:

| Variable | Purpose |
| --- | --- |
| `APP_KEY` | Encryption key for sessions, encrypted columns and secrets |
| `APP_ENV` | `production` on servers |
| `APP_URL` | Public panel URL, used by host validation |
| `AGENT_SIGNING_KEY` | Base64 32-byte Ed25519 seed used to sign jobs for agents |

Generate `AGENT_SIGNING_KEY` once with:

```shell
laravel veehost:agent-key
```

Store it in `.env` or in the service environment, not in the repository. Rotating it changes the key agents verify jobs with, so existing nodes must re-enroll (rotate node tokens) after a rotation.

### Migrations and seeders

```shell
laravel migrate --force
laravel db:seed roles
laravel db:seed runtime_profiles
laravel db:seed users
```

- `roles` creates the permission catalog, the `admin` and `customer` roles, and the `super_admin` role with every permission.
- `runtime_profiles` creates the default runtime profiles used when creating websites. Re-running is safe.
- `users` gives the super administrator account (`mojtaba.meskin@gmail.com`) the `super_admin` role. If the account does not exist, the seeder creates it only when `SUPER_ADMIN_PASSWORD` is set in the environment; otherwise it skips creation. Re-running the seeder is safe and keeps the role attached.

## Node API behind Nginx with mutual TLS

The agent talks to `/api/node/` over HTTPS. Nginx terminates TLS, requires a client certificate from the VeeHost Node CA for `/api/node/`, and forwards the request to the control plane on loopback.

1. Create a private Node CA (not committed, kept outside the repository):

```shell
openssl genrsa -out /etc/veehost/node-ca.key 4096
openssl req -x509 -new -nodes -key /etc/veehost/node-ca.key -sha256 -days 3650 \
  -subj "/CN=VeeHost Node CA" -out /etc/veehost/node-ca.crt
```

2. Issue one client certificate per node, for example for `node-eu-1`:

```shell
openssl genrsa -out /etc/veehost/nodes/node-eu-1.key 2048
openssl req -new -key /etc/veehost/nodes/node-eu-1.key -subj "/CN=node-eu-1" \
  -out /tmp/node-eu-1.csr
openssl x509 -req -in /tmp/node-eu-1.csr -CA /etc/veehost/node-ca.crt \
  -CAkey /etc/veehost/node-ca.key -CAcreateserial -days 825 -sha256 \
  -out /etc/veehost/nodes/node-eu-1.crt
```

Copy `node-eu-1.key`, `node-eu-1.crt` and `node-ca.crt` to the node, readable only by the agent user (`0600` for the key).

3. Nginx server block (add inside the TLS server for the panel domain):

```nginx
# Node agent API: mutual TLS required.
location /api/node/ {
    ssl_client_certificate /etc/veehost/node-ca.crt;
    ssl_verify_client on;
    ssl_verify_depth 2;

    # Never pass client-supplied certificate headers upstream.
    proxy_set_header X-SSL-Client-Verify "";
    proxy_set_header X-SSL-Client-Fingerprint "";

    proxy_pass http://127.0.0.1:8000;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto https;
}
```

4. Check and reload Nginx only after validation:

```shell
nginx -t && systemctl reload nginx
```

Notes:

- Check existing server blocks and ports first; do not change ports of running services.
- A failed `nginx -t` keeps the current configuration.
- Revoking access: `laravel veehost:revoke-node-credentials <node>` or `laravel veehost:rotate-node-token <node>` stops the old agent credential immediately. Remove the node certificate from the CA and reload Nginx as well.

## Node agent

Install the agent binary built from `tools/veehost-agent` on the node. Example systemd unit (`/etc/systemd/system/veehost-agent.service`):

```ini
[Unit]
Description=VeeHost node agent
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=veehost-agent
Group=veehost-agent
StateDirectory=veehost-agent
WorkingDirectory=/var/lib/veehost-agent
ExecStart=/usr/local/bin/veehost-agent \
  --server https://panel.veehost.ir \
  --node node-eu-1 \
  --key-file /var/lib/veehost-agent/agent.key
Restart=on-failure
RestartSec=10
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/veehost-agent

[Install]
WantedBy=multi-user.target
```

Enrollment step, run once on the node with the bootstrap token:

```shell
laravel veehost:register-node node-eu-1 --hostname eu1.example.com --ip-address 203.0.113.10
sudo -u veehost-agent /usr/local/bin/veehost-agent \
  --server https://panel.veehost.ir \
  --node node-eu-1 \
  --token <bootstrap-token> \
  --key-file /var/lib/veehost-agent/agent.key \
  --once
```

The agent writes `/var/lib/veehost-agent/agent.key` (mode `0600`, owner `veehost-agent`) and does not need the token again. Then:

```shell
systemctl enable --now veehost-agent
journalctl -u veehost-agent -f
```

## Verification

1. `curl https://panel.veehost.ir/up` returns `200`.
2. Without a client certificate, `curl -X POST https://panel.veehost.ir/api/node/heartbeat` fails at the TLS handshake (`400 No required SSL certificate was sent`).
3. `laravel veehost:register-node` prints a token once; after `veehost-agent --once` with that token, `nodes.status` is `online` and `node_heartbeats` has a new row.
4. A second run of the agent without `--token` works with the saved key.
5. `laravel veehost:rotate-node-token <node>` makes the old agent fail with `401` until it re-enrolls with the new token.

## Rollback

- Control plane: keep the previous release directory and database backup; restore the directory, restore the database dump, run `laravel migrate --force` only forward, never edit deployed migrations.
- Nginx: keep a copy of the previous server block; restore it and run `nginx -t && systemctl reload nginx`.
- Agent: stop and disable the unit, remove `/etc/systemd/system/veehost-agent.service` and `systemctl daemon-reload`. Nothing on the node's hosted sites is touched by the agent in this phase.
