# Server discovery tool

`veehost-discovery` is a standalone, read-only command-line tool. It inspects a server and reports what VeeHost will find there: the host, installed services and the websites configured in nginx. It is the first step before importing existing servers into VeeHost.

The tool lives in `tools/veehost-discovery` and is a separate Rust package from the control plane.

## Safety

The tool never changes the server:

- It reads text files such as `/etc/os-release`, `/proc/meminfo` and `/proc/sys/kernel/osrelease`.
- It runs only read-only commands: version flags of installed tools, `systemctl is-active`, `nginx -T` and `df -PTm`.
- It does not read or print environment files, private keys, certificates, database dumps or user data. For certificates and roots it reports paths only.
- It does not install, start, stop or restart services.

## Usage

```shell
cargo run --manifest-path tools/veehost-discovery/Cargo.toml
cargo run --manifest-path tools/veehost-discovery/Cargo.toml -- --json
cargo run --manifest-path tools/veehost-discovery/Cargo.toml -- --help
```

Build a release binary:

```shell
cargo build --release --manifest-path tools/veehost-discovery/Cargo.toml
```

The binary is written to `tools/veehost-discovery/target/release/veehost-discovery`.

| Option | Effect |
| --- | --- |
| (none) | Print a short text report |
| `--json` | Print the report as pretty JSON |
| `--version` | Print the tool version |
| `-h`, `--help` | Print usage |

The exit code is `0` when the report is printed. It is `2` for an unknown option and `1` when the report cannot be encoded.

## Report contents

| Section | Fields | Source |
| --- | --- | --- |
| `host` | hostname, operating system, kernel, architecture, CPU cores, memory in MB, disks | `HOSTNAME`, `/etc/os-release`, `/proc/sys/kernel/osrelease`, `/proc/meminfo`, `df -PTm` |
| `services` | name, installed, version, active | version flags of `nginx`, `php`, `psql`, `mysql`/`mariadb`, `redis-server`, `docker`; `systemctl is-active` |
| `websites` | server names, listen addresses, kind, root, PHP socket, proxy targets, certificate path | `nginx -T` |
| `warnings` | skipped steps and errors that did not stop the run | tool |

The JSON report also carries `schema_version` (currently `1`).

### Website detection

Each `server` block in the nginx configuration becomes one website:

| Kind | Rule |
| --- | --- |
| `process` | Has a `proxy_pass` target and no `fastcgi_pass` |
| `laravel` | Has a `fastcgi_pass` target and `<root>/artisan` exists |
| `php` | Has a `fastcgi_pass` target without Laravel |
| `static` | Has a `root` and no PHP or proxy target |
| `unknown` | None of the above |

Server names: `_` (catch-all), empty names and regular expressions are skipped. `upstream` blocks are not websites.

## Limits

- Website detection reads the nginx configuration. Apache and Caddy configurations are not parsed yet.
- PHP-FPM pools, databases, cron jobs, mail servers and containers are not inspected yet.
- On systems without nginx the website list is empty and a warning explains why.
- On systems without `systemctl` the `active` field is `null` when the state is unknown.
