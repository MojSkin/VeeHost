# Node agent

`veehost-agent` is the process that runs on every server node. It reports a heartbeat to the control plane and executes jobs that the panel queues for that node. The agent lives in `tools/veehost-agent` and is a separate Rust package from the control plane.

## Register a node

```shell
laravel veehost:register-node node-eu-1 --hostname eu1.example.com --ip-address 203.0.113.10
```

The command creates the node with status `pending` and prints an agent token once. The database stores only a bcrypt hash of the token. Run the command again for a new node; duplicate names are rejected.

## Run the agent

```shell
cargo run --manifest-path tools/veehost-agent/Cargo.toml -- \
  --server https://panel.example.com \
  --node node-eu-1 \
  --token <token>
```

| Option | Effect |
| --- | --- |
| `--server <url>` | Base URL of the control plane. Required. |
| `--node <name>` | Node name from `veehost:register-node`. Required. |
| `--token <token>` | Agent token. Required. |
| `--interval <seconds>` | Seconds between cycles. Default `30`. |
| `--once` | Run one heartbeat and job cycle, then exit. |
| `-h`, `--help`, `--version` | Print usage or the agent version. |

Each cycle sends a heartbeat, then claims and runs pending jobs for the node one by one.

## Control-plane API

API routes are under `/api`:

| Route | Body fields | Effect |
| --- | --- | --- |
| `POST /api/node/heartbeat` | `node`, `token`, optional `hostname`, `ip_address` | Sets the node to `online`, updates `last_seen_at`, and stores a new hostname or IP address |
| `POST /api/node/jobs/claim` | `node`, `token` | Claims the oldest `pending` job for the node: sets it to `running` and increments `attempts`. Returns `{ "job": null }` when there is no work. |
| `POST /api/node/jobs/complete` | `node`, `token`, `job_id`, `status` (`completed` or `failed`), optional `output` | Stores the result and `completed_at`. A node can complete only its own jobs. |

Authentication: the node name and token are checked against the stored bcrypt hash. A missing node, wrong token, or a node without a token returns `401`.

## Job kinds

The agent runs only job kinds on a fixed list. Any other kind is reported as `failed` with an `Unsupported job kind` message.

| Kind | Result |
| --- | --- |
| `noop.ping` | `completed`, output `{"pong":true}` |

More job kinds (discovery, website checks, service reloads) are added with explicit, validated handlers.

## Security notes

- Tokens are 48 random characters from the operating system random generator and are stored hashed.
- Transport security: run the control plane behind TLS (HTTPS) in production. The agent talks to the control plane over TLS through the `https://` server URL. Mutual TLS with per-node client certificates is planned as the next hardening step and is not implemented yet.
- The agent does not run shell commands from job payloads.

## Tests

```shell
cargo test --manifest-path tools/veehost-agent/Cargo.toml
```

Control-plane side of the protocol is covered by `tests/node_api.rs` in the main package.
