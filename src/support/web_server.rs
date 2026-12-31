use veehost_protocol::sha256_hex;

use crate::models::{Domain, Website};

pub const SITE_TYPES: &[&str] = &["static", "php", "laravel", "wordpress", "static-build", "process-app", "docker-app"];

/// The runtime kind a website type needs. `static` and `static-build` use `none` explicitly.
pub fn runtime_kind_for(website_type: &str) -> Option<&'static str> {
    match website_type {
        "static" | "static-build" => Some("none"),
        "php" | "laravel" | "wordpress" => Some("php-fpm"),
        "process-app" => Some("node"),
        "docker-app" => Some("docker"),
        _ => None,
    }
}

pub fn slugify(input: &str) -> String {
    let mut slug = String::with_capacity(input.len());
    let mut last_dash = false;

    for character in input.trim().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() { "site".to_owned() } else { slug }
}

pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 100
        && slug
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
}

pub fn valid_document_root(root: &str) -> bool {
    let root = root.trim();

    if root == "." {
        return true;
    }

    if root.is_empty() || root.len() > 255 || root.starts_with('/') || root.contains('\\') {
        return false;
    }

    root.split('/').all(|segment| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && !segment.starts_with('.')
            && segment
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    })
}

pub fn valid_domain(domain: &str) -> bool {
    let domain = domain.trim();

    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        return false;
    }

    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
    })
}

pub fn valid_port(port: i32) -> bool {
    (1..=65535).contains(&port)
}

/// Standard site layout from the implementation guide:
/// /home/veehost/tenants/TENANT_ID/sites/SITE_ID/current/DOCUMENT_ROOT
pub fn site_root(website: &Website) -> String {
    let base = format!(
        "/home/veehost/tenants/{}/sites/{}/current",
        website.tenant_id, website.id
    );
    join_document_root(&base, &website.document_root)
}

fn join_document_root(base: &str, document_root: &str) -> String {
    let root = document_root.trim().trim_matches('/');

    if root.is_empty() || root == "." {
        base.to_owned()
    } else {
        format!("{base}/{root}")
    }
}

/// Root folder for an active release, keeping the website's relative document root.
pub fn release_site_root(website: &Website, release_path: &str) -> String {
    let base = release_path.trim().trim_end_matches(['/', '\\']);
    join_document_root(base, &website.document_root)
}

pub fn site_base_path(website: &Website) -> String {
    format!("/home/veehost/tenants/{}/sites/{}", website.tenant_id, website.id)
}

pub fn nginx_config_path(website: &Website) -> String {
    format!("/etc/nginx/veehost/{}.conf", website.slug)
}

pub fn php_fpm_pool_path(website: &Website) -> String {
    let version = website.php_version.as_deref().unwrap_or("8.3");
    format!("/etc/php/{version}/fpm/pool.d/veehost-{}.conf", website.slug)
}

pub fn web_user(website: &Website) -> String {
    format!("veehost_{}_{}", website.tenant_id, website.slug.replace('-', "_"))
}

fn server_names(website: &Website, domains: &[Domain]) -> String {
    let mut names: Vec<String> = domains
        .iter()
        .filter(|domain| domain.status == "active")
        .map(|domain| domain.name.clone())
        .collect();

    if names.is_empty()
        && let Some(primary) = website.primary_domain.clone()
    {
        names.push(primary);
    }

    if names.is_empty() {
        "_".to_owned()
    } else {
        names.join(" ")
    }
}

/// Certificate files that certbot creates for a domain.
pub fn certificate_paths(domain: &str) -> (String, String) {
    let base = format!("/etc/letsencrypt/live/{domain}");
    (format!("{base}/fullchain.pem"), format!("{base}/privkey.pem"))
}

fn render_server(website: &Website, names: &str, listen: &str, root: &str) -> String {
    match website.website_type.as_str() {
        "wordpress" => {
            let version = website.php_version.as_deref().unwrap_or("8.3");
            format!(
                "server {{\n{listen}    server_name {names};\n    root {root};\n    index index.php;\n\n    location = /favicon.ico {{\n        log_not_found off;\n        access_log off;\n    }}\n\n    location = /robots.txt {{\n        allow all;\n        log_not_found off;\n        access_log off;\n    }}\n\n    location ~ /\\.(?!well-known) {{\n        deny all;\n    }}\n\n    location = /wp-config.php {{\n        deny all;\n    }}\n\n    location / {{\n        try_files $uri $uri/ /index.php?$args;\n    }}\n\n    location ~ \\.php$ {{\n        include fastcgi_params;\n        fastcgi_pass unix:/run/php/php{version}-fpm-{slug}.sock;\n        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n    }}\n}}\n",
                slug = website.slug
            )
        }
        "php" | "laravel" => {
            let version = website.php_version.as_deref().unwrap_or("8.3");
            format!(
                "server {{\n{listen}    server_name {names};\n    root {root};\n    index index.php index.html index.htm;\n\n    location ~ /\\.(?!well-known) {{\n        deny all;\n    }}\n\n    location / {{\n        try_files $uri $uri/ /index.php?$query_string;\n    }}\n\n    location ~ \\.php$ {{\n        include fastcgi_params;\n        fastcgi_pass unix:/run/php/php{version}-fpm-{slug}.sock;\n        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n    }}\n}}\n",
                slug = website.slug
            )
        }
        "process-app" | "docker-app" => {
            let port = website.upstream_port.unwrap_or(8000);
            format!(
                "server {{\n{listen}    server_name {names};\n\n    location ~ /\\.(?!well-known) {{\n        deny all;\n    }}\n\n    location / {{\n        proxy_pass http://127.0.0.1:{port};\n        proxy_http_version 1.1;\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n    }}\n}}\n"
            )
        }
        "static-build" => format!(
            "server {{\n{listen}    server_name {names};\n    root {root};\n    index index.html;\n\n    location ~ /\\.(?!well-known) {{\n        deny all;\n    }}\n\n    location / {{\n        try_files $uri $uri/ /index.html;\n    }}\n}}\n"
        ),
        _ => format!(
            "server {{\n{listen}    server_name {names};\n    root {root};\n    index index.html index.htm;\n\n    location ~ /\\.(?!well-known) {{\n        deny all;\n    }}\n\n    location / {{\n        try_files $uri $uri/ =404;\n    }}\n}}\n"
        ),
    }
}

/// Render a minimal Nginx config for a suspended website. Every request gets 503.
pub fn render_suspended_nginx(website: &Website, domains: &[Domain]) -> String {
    let headers = "# Managed by VeeHost. Website suspended. Do not edit by hand.\n";
    let names = server_names(website, domains);
    let block = |listen: &str, server_name: &str| {
        format!(
            "server {{\n{listen}    server_name {server_name};\n    return 503;\n}}\n"
        )
    };
    let mut config = format!("{headers}{}", block("    listen 80;\n", &names));

    for domain in domains
        .iter()
        .filter(|domain| domain.status == "active" && domain.ssl_enabled && valid_domain(&domain.name))
    {
        let (certificate, key) = certificate_paths(&domain.name);
        let listen =
            format!("    listen 443 ssl;\n    ssl_certificate {certificate};\n    ssl_certificate_key {key};\n");
        config.push('\n');
        config.push_str(&block(&listen, &domain.name));
    }

    config
}

fn render_nginx_with_root(website: &Website, domains: &[Domain], root: &str) -> String {
    if website.status == "suspended" {
        return render_suspended_nginx(website, domains);
    }
    let headers = "# Managed by VeeHost. Do not edit by hand.\n";
    let names = server_names(website, domains);
    let mut config = format!("{headers}{}", render_server(website, &names, "    listen 80;\n", root));

    for domain in domains
        .iter()
        .filter(|domain| domain.status == "active" && domain.ssl_enabled && valid_domain(&domain.name))
    {
        let (certificate, key) = certificate_paths(&domain.name);
        let listen =
            format!("    listen 443 ssl;\n    ssl_certificate {certificate};\n    ssl_certificate_key {key};\n");
        config.push('\n');
        config.push_str(&render_server(website, &domain.name, &listen, root));
    }

    config
}

/// Render the Nginx site config. All values come from validated fields.
/// Active domains with SSL enabled also get a `listen 443 ssl` server block.
pub fn render_nginx(website: &Website, domains: &[Domain]) -> String {
    render_nginx_with_root(website, domains, &site_root(website))
}

/// Render Nginx with the root folder of the active release and the relative document root.
pub fn render_nginx_for_release(website: &Website, domains: &[Domain], release_path: &str) -> String {
    render_nginx_with_root(website, domains, &release_site_root(website, release_path))
}

fn render_php_fpm_with_root(website: &Website, root: &str) -> Option<String> {
    if website.status == "suspended" {
        return None;
    }
    if !matches!(website.website_type.as_str(), "php" | "laravel" | "wordpress") {
        return None;
    }

    let version = website.php_version.as_deref().unwrap_or("8.3");
    let user = web_user(website);
    let socket = format!("/run/php/php{version}-fpm-{}.sock", website.slug);

    Some(format!(
        "; Managed by VeeHost. Do not edit by hand.\n[veehost-{slug}]\nuser = {user}\ngroup = {user}\nlisten = {socket}\nlisten.owner = www-data\nlisten.group = www-data\nlisten.mode = 0660\npm = dynamic\npm.max_children = 10\npm.start_servers = 2\npm.min_spare_servers = 1\npm.max_spare_servers = 3\nchdir = {root}\n",
        slug = website.slug,
        root = root,
    ))
}

/// Render a dedicated PHP-FPM pool for PHP and Laravel sites. Static sites get no pool.
pub fn render_php_fpm(website: &Website) -> Option<String> {
    render_php_fpm_with_root(website, &site_root(website))
}

/// Render the PHP-FPM pool with the active release root folder.
pub fn render_php_fpm_for_release(website: &Website, release_path: &str) -> Option<String> {
    render_php_fpm_with_root(website, &release_site_root(website, release_path))
}

pub fn checksum(config: &str) -> String {
    sha256_hex(config)
}
