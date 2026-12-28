//! Pure parsers for configuration and system text. They do not read the filesystem or run commands.

use crate::model::{DiskInfo, SiteKind, WebsiteInfo};

#[derive(Debug, Clone)]
struct Node {
    name: String,
    args: Vec<String>,
    children: Vec<Node>,
}

/// Split an nginx configuration into tokens: words, `{`, `}` and `;`. Comments and quotes are handled.
fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
        } else if ch == '#' {
            for skipped in chars.by_ref() {
                if skipped == '\n' {
                    break;
                }
            }
        } else if ch == '{' || ch == '}' || ch == ';' {
            chars.next();
            tokens.push(ch.to_string());
        } else if ch == '"' || ch == '\'' {
            let quote = ch;
            chars.next();
            let mut value = String::new();

            while let Some(next) = chars.next() {
                if next == quote {
                    break;
                }

                if next == '\\' {
                    if let Some(escaped) = chars.next() {
                        value.push(escaped);
                    }
                } else {
                    value.push(next);
                }
            }

            tokens.push(value);
        } else {
            let mut value = String::new();

            while let Some(&next) = chars.peek() {
                if next.is_whitespace() || next == '{' || next == '}' || next == ';' || next == '#' {
                    break;
                }

                value.push(next);
                chars.next();
            }

            tokens.push(value);
        }
    }

    tokens
}

fn parse_block(tokens: &[String], pos: &mut usize) -> Vec<Node> {
    let mut nodes = Vec::new();

    while *pos < tokens.len() {
        let token = &tokens[*pos];

        if token == "}" {
            *pos += 1;
            break;
        }

        if token == ";" || token == "{" {
            *pos += 1;
            continue;
        }

        let name = token.clone();
        *pos += 1;
        let mut args = Vec::new();

        while *pos < tokens.len() && tokens[*pos] != ";" && tokens[*pos] != "{" && tokens[*pos] != "}" {
            args.push(tokens[*pos].clone());
            *pos += 1;
        }

        if *pos < tokens.len() && tokens[*pos] == "{" {
            *pos += 1;
            let children = parse_block(tokens, pos);
            nodes.push(Node { name, args, children });
        } else {
            if *pos < tokens.len() && tokens[*pos] == ";" {
                *pos += 1;
            }

            nodes.push(Node {
                name,
                args,
                children: Vec::new(),
            });
        }
    }

    nodes
}

fn collect_directives<'a>(nodes: &'a [Node], name: &str, found: &mut Vec<&'a [String]>) {
    for node in nodes {
        if node.name == name {
            found.push(&node.args);
        }

        collect_directives(&node.children, name, found);
    }
}

fn direct_args<'a>(node: &'a Node, name: &str) -> Option<&'a [String]> {
    node.children
        .iter()
        .find(|child| child.name == name)
        .map(|child| child.args.as_slice())
}

fn first_value(args: Option<&[String]>) -> Option<String> {
    args.and_then(|values| values.first())
        .filter(|value| !value.is_empty())
        .cloned()
}

fn find_servers<'a>(nodes: &'a [Node], servers: &mut Vec<&'a Node>) {
    for node in nodes {
        if node.name == "server" && !node.children.is_empty() {
            servers.push(node);
        } else {
            find_servers(&node.children, servers);
        }
    }
}

/// Classify a website from the signals in its nginx server block.
pub fn classify(root: Option<&str>, php_socket: Option<&str>, upstreams: &[String], has_artisan: bool) -> SiteKind {
    if !upstreams.is_empty() && php_socket.is_none() {
        return SiteKind::Process;
    }

    if php_socket.is_some() {
        return if has_artisan { SiteKind::Laravel } else { SiteKind::Php };
    }

    if root.is_some() {
        return SiteKind::Static;
    }

    SiteKind::Unknown
}

/// Parse the text printed by `nginx -T` into website descriptions.
///
/// `is_file` answers whether a path exists as a file on the host. It is injected so the parser
/// stays pure and testable; production passes a filesystem check.
pub fn parse_nginx(input: &str, is_file: &dyn Fn(&str) -> bool) -> Vec<WebsiteInfo> {
    let tokens = tokenize(input);
    let mut pos = 0;
    let tree = parse_block(&tokens, &mut pos);
    let mut servers = Vec::new();
    find_servers(&tree, &mut servers);

    let mut websites = Vec::new();

    for server in servers {
        let mut names: Vec<String> = direct_args(server, "server_name")
            .map(|args| {
                args.iter()
                    .filter(|name| !name.is_empty() && !name.starts_with('~') && name.as_str() != "_")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names.dedup();

        let mut listens: Vec<&[String]> = Vec::new();
        collect_directives(&server.children, "listen", &mut listens);
        let mut listen_values: Vec<String> = Vec::new();
        for args in listens {
            if let Some(first) = args.first()
                && !first.is_empty()
                && !listen_values.contains(first)
            {
                listen_values.push(first.clone());
            }
        }

        let root = first_value(direct_args(server, "root"));
        let certificate = first_value(direct_args(server, "ssl_certificate"));

        let mut fastcgi: Vec<&[String]> = Vec::new();
        collect_directives(&server.children, "fastcgi_pass", &mut fastcgi);
        let php_socket = fastcgi
            .iter()
            .filter_map(|args| args.first())
            .find(|value| !value.is_empty())
            .cloned();

        let mut proxy: Vec<&[String]> = Vec::new();
        collect_directives(&server.children, "proxy_pass", &mut proxy);
        let upstreams: Vec<String> = proxy
            .iter()
            .filter_map(|args| args.first())
            .filter(|value| !value.is_empty())
            .cloned()
            .collect();

        let has_artisan = root
            .as_deref()
            .filter(|path| path.starts_with('/'))
            .is_some_and(|path| is_file(&format!("{}/artisan", path.trim_end_matches('/'))));

        let kind = classify(root.as_deref(), php_socket.as_deref(), &upstreams, has_artisan);

        websites.push(WebsiteInfo {
            server_names: names,
            listens: listen_values,
            kind,
            root,
            php_socket,
            upstreams,
            certificate,
        });
    }

    websites
}

/// Parse `MemTotal` from `/proc/meminfo` and return megabytes.
pub fn parse_memory_total_mb(meminfo: &str) -> u64 {
    meminfo
        .lines()
        .find_map(|line| {
            let rest = line.strip_prefix("MemTotal:")?;
            let kilobytes: u64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
            Some(kilobytes / 1024)
        })
        .unwrap_or(0)
}

/// Parse `PRETTY_NAME` from `/etc/os-release`.
pub fn parse_os_pretty_name(os_release: &str) -> Option<String> {
    os_release.lines().find_map(|line| {
        let value = line.strip_prefix("PRETTY_NAME=")?.trim();
        let value = value.trim_matches('"').trim_matches('\'');

        (!value.is_empty()).then(|| value.to_owned())
    })
}

/// Parse the `df -PTm` table into disk entries for real filesystems.
pub fn parse_df(output: &str) -> Vec<DiskInfo> {
    const FILE_SYSTEMS: &[&str] = &[
        "ext2", "ext3", "ext4", "xfs", "btrfs", "f2fs", "vfat", "zfs", "jfs", "reiserfs",
    ];

    output
        .lines()
        .skip(1)
        .filter_map(|line| {
            let columns: Vec<&str> = line.split_whitespace().collect();

            if columns.len() < 7 {
                return None;
            }

            let device = columns[0];
            let file_system = columns[1];
            let total_mb: u64 = columns[2].parse().ok()?;
            let available_mb: u64 = columns[4].parse().ok()?;
            let mount_point = columns[6];

            if !mount_point.starts_with('/') || total_mb < 1024 || !FILE_SYSTEMS.contains(&file_system) {
                return None;
            }

            Some(DiskInfo {
                device: device.to_owned(),
                mount_point: mount_point.to_owned(),
                file_system: file_system.to_owned(),
                total_mb,
                available_mb,
            })
        })
        .collect()
}

/// Parse the first line of a version command output and shorten it for reports.
pub fn clean_version(output: &str) -> Option<String> {
    let line = output.lines().map(str::trim).find(|line| !line.is_empty())?;

    Some(line.chars().take(120).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn never(_: &str) -> bool {
        false
    }

    fn artisan_at(expected: &'static str) -> impl Fn(&str) -> bool {
        move |path| path == expected
    }

    #[test]
    fn parses_a_static_website() {
        let config = r#"
            server {
                listen 80;
                server_name example.com www.example.com;
                root /var/www/example;
                index index.html;
            }
        "#;

        let sites = parse_nginx(config, &never);

        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].server_names, vec!["example.com", "www.example.com"]);
        assert_eq!(sites[0].listens, vec!["80"]);
        assert_eq!(sites[0].kind, SiteKind::Static);
        assert_eq!(sites[0].root.as_deref(), Some("/var/www/example"));
    }

    #[test]
    fn detects_php_and_laravel_from_fastcgi_and_artisan() {
        let config = r#"
            server {
                listen 443 ssl;
                server_name blog.example.com;
                root /var/www/blog/public;
                ssl_certificate /etc/letsencrypt/live/blog.example.com/fullchain.pem;

                location ~ \.php$ {
                    include fastcgi_params;
                    fastcgi_pass unix:/run/php/php8.3-fpm.sock;
                }
            }
        "#;

        let php = parse_nginx(config, &never);
        assert_eq!(php[0].kind, SiteKind::Php);
        assert_eq!(php[0].php_socket.as_deref(), Some("unix:/run/php/php8.3-fpm.sock"));
        assert_eq!(
            php[0].certificate.as_deref(),
            Some("/etc/letsencrypt/live/blog.example.com/fullchain.pem")
        );
        assert_eq!(php[0].listens, vec!["443"]);

        let laravel = parse_nginx(config, &artisan_at("/var/www/blog/public/artisan"));
        assert_eq!(laravel[0].kind, SiteKind::Laravel);
    }

    #[test]
    fn detects_process_applications_from_proxy_pass() {
        let config = r#"
            server {
                listen 80;
                server_name app.example.com;

                location / {
                    proxy_pass http://127.0.0.1:3000;
                    proxy_set_header Host $host;
                }
            }
        "#;

        let sites = parse_nginx(config, &never);

        assert_eq!(sites[0].kind, SiteKind::Process);
        assert_eq!(sites[0].upstreams, vec!["http://127.0.0.1:3000"]);
    }

    #[test]
    fn ignores_comments_default_names_and_regex_names() {
        let config = r#"
            # server { server_name hidden.example.com; }
            server {
                listen 80 default_server;
                server_name _ ~^www\.(?<domain>.+)$ real.example.com;
            }
        "#;

        let sites = parse_nginx(config, &never);

        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].server_names, vec!["real.example.com"]);
        assert_eq!(sites[0].kind, SiteKind::Unknown);
    }

    #[test]
    fn skips_upstream_blocks_and_keeps_multiple_servers_apart() {
        let config = r#"
            upstream app_backend {
                server 127.0.0.1:8080;
            }

            server {
                listen 80;
                server_name first.example.com;
                root /srv/first;
            }

            server {
                listen 8080;
                server_name second.example.com;
                location / {
                    proxy_pass http://app_backend;
                }
            }
        "#;

        let sites = parse_nginx(config, &never);

        assert_eq!(sites.len(), 2);
        assert_eq!(sites[0].server_names, vec!["first.example.com"]);
        assert_eq!(sites[1].server_names, vec!["second.example.com"]);
        assert_eq!(sites[1].kind, SiteKind::Process);
    }

    #[test]
    fn reads_system_text_files() {
        let meminfo = "MemTotal:        4096000 kB\nMemFree:          200000 kB\n";
        assert_eq!(parse_memory_total_mb(meminfo), 4000);
        assert_eq!(parse_memory_total_mb("garbage"), 0);

        let release = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n";
        assert_eq!(parse_os_pretty_name(release).as_deref(), Some("Ubuntu 24.04.1 LTS"));
    }

    #[test]
    fn parses_df_output_and_skips_tiny_or_virtual_mounts() {
        let output = "Filesystem     Type  1M-blocks  Used Available Capacity Mounted on\n\
                      /dev/sda1      ext4      40000 12000     26000      32% /\n\
                      tmpfs          tmpfs      8000     0      8000       0% /run\n\
                      /dev/sda2      ext4        500   400       100      80% /boot\n";

        let disks = parse_df(output);

        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].mount_point, "/");
        assert_eq!(disks[0].total_mb, 40000);
        assert_eq!(disks[0].available_mb, 26000);
    }
}
