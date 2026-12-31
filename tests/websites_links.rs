use app::models::{Role, User};
use app::support::permissions as catalog;
use laravel::testing::prelude::*;

fn unique_slug(prefix: &str) -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{prefix}-{}", n % 1_000_000_000)
}

#[laravel::test]
async fn every_website_action_link_opens_in_the_panel(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;

    app.post("/websites")
        .acting_as(&user)
        .form([
            ("name", "Links Site"),
            ("website_type", "static"),
            ("document_root", "public"),
            ("slug", unique_slug("links-site").as_str()),
        ])
        .await
        .assert_redirect_to("/websites");

    let page = app.get("/websites").acting_as(&user).await.assert_inertia();
    let id = page
        .prop("websites.0.id")
        .and_then(|value| value.as_u64())
        .expect("website id");

    for (path, component) in [
        (format!("/websites/{id}/files"), "Files/Index"),
        (format!("/websites/{id}/backups"), "Websites/Backups"),
        (format!("/websites/{id}/logs"), "Websites/Logs"),
        (format!("/websites/{id}/cron"), "Websites/CronJobs"),
        (format!("/websites/{id}/releases"), "Websites/Releases"),
        (format!("/websites/{id}/dns"), "Websites/Dns"),
        (format!("/websites/{id}/process/logs"), "Websites/ProcessLogs"),
    ] {
        app.get(&path)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }

    Ok(())
}

#[laravel::test]
async fn every_inertia_page_used_by_a_handler_has_a_vue_file(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let pages_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/js/pages");
    let handler_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    let mut checked = 0;
    for entry in walk_rs_files(&handler_dir) {
        let source = std::fs::read_to_string(&entry).map_err(|_| laravel::abort(500))?;
        for name in render_names(&source) {
            let file = pages_dir.join(format!("{name}.vue"));
            assert!(file.is_file(), "missing Vue page {name}.vue for {}", entry.display());
            checked += 1;
        }
    }
    assert!(checked >= 30, "expected to check every rendered page, checked {checked}");

    Ok(())
}

fn walk_rs_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk_rs_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}

/// Extract the page name from `inertia::render("Page/Name", ...)` calls, including multi-line calls.
fn render_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(index) = rest.find("inertia::render(") {
        rest = &rest[index + "inertia::render(".len()..];
        let after = rest.trim_start();
        let Some(after_quote) = after.strip_prefix('"') else {
            continue;
        };
        if let Some(end) = after_quote.find('"') {
            names.push(after_quote[..end].to_owned());
        }
    }
    names
}
