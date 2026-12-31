use app::models::{Role, Tenant, User, Website, WebsiteRelease, WebsiteWebServerConfig};
use app::support::permissions as catalog;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use std::io::{Cursor, Write};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_id() -> u64 {
    let n = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    1_000_000 + (t % 1_000_000_000) + n
}

async fn admin() -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    let r = Role::query().filter(Role::name.eq(catalog::ADMIN_ROLE)).first_or_fail().await?;
    admin.roles().attach(r.id).await?;
    Ok(admin)
}

async fn site(user: &User) -> laravel::Result<Website> {
    let id = unique_id();
    let tenant = create!(Tenant {
        parent_id: None,
        name: format!("Deploy Tenant {}", user.id),
        slug: format!("deploy-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        id: id,
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: format!("Deploy Site {}", user.id),
        slug: format!("deploy-site-{}", user.id),
        primary_domain: None,
        website_type: "static",
        document_root: "public",
        status: "active",
    })
    .await
}

fn make_zip_bytes() -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(cursor);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("index.html", options).unwrap();
    zip.write_all(b"hello from zip").unwrap();
    zip.finish().unwrap().into_inner()
}

fn make_zip_with(path: &str, content: &[u8]) -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(cursor);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(path, options).unwrap();
    zip.write_all(content).unwrap();
    zip.finish().unwrap().into_inner()
}

fn make_git_repo() -> String {
    let dir = std::env::temp_dir().join(format!("veehost-test-repo-{}-{}", std::process::id(), unique_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "hello").unwrap();
    Command::new("git").args(["init"]).current_dir(&dir).status().unwrap();
    Command::new("git").args(["config", "user.email", "t@t.com"]).current_dir(&dir).status().unwrap();
    Command::new("git").args(["config", "user.name", "t"]).current_dir(&dir).status().unwrap();
    Command::new("git").args(["add", "."]).current_dir(&dir).status().unwrap();
    Command::new("git").args(["commit", "-m", "init"]).current_dir(&dir).status().unwrap();
    dir.to_string_lossy().to_string()
}

#[laravel::test]
async fn zip_deploy_creates_an_active_release(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;
    let bytes = make_zip_bytes();

    app.post(format!("/websites/{}/deploy/zip", website.id))
        .acting_as(&user)
        .attach("zip_file", Attachment::from_data(bytes, "site.zip"))
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    let releases = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .get()
        .await?;
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].status, "active");
    assert!(std::path::Path::new(&releases[0].path).join("index.html").exists());
    let website = Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?;
    assert_eq!(website.document_root, "public");

    Ok(())
}

#[laravel::test]
async fn deploy_and_rollback_serve_the_active_release_with_the_relative_document_root(
    app: Application,
) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/deploy/zip", website.id))
        .acting_as(&user)
        .attach("zip_file", Attachment::from_data(make_zip_with("public/index.html", b"first"), "first.zip"))
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));
    let first = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .order_by(WebsiteRelease::id.asc())
        .first_or_fail()
        .await?;
    assert!(std::path::Path::new(&first.path).join("public/index.html").exists());

    app.post(format!("/websites/{}/deploy/zip", website.id))
        .acting_as(&user)
        .attach("zip_file", Attachment::from_data(make_zip_with("public/index.html", b"second"), "second.zip"))
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));
    let second = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .order_by(WebsiteRelease::id.desc())
        .first_or_fail()
        .await?;
    assert_ne!(first.path, second.path);

    let website = Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?;
    assert_eq!(website.document_root, "public");
    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains(&format!("root {}/public;", second.path)));
    assert!(!nginx.config.contains("root /home/veehost/tenants/"));

    app.post(format!("/websites/{}/releases/{}/rollback", website.id, first.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    let website = Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?;
    assert_eq!(website.document_root, "public");
    let nginx = WebsiteWebServerConfig::query()
        .filter(WebsiteWebServerConfig::website_id.eq(website.id) & WebsiteWebServerConfig::engine.eq("nginx"))
        .order_by(WebsiteWebServerConfig::version.desc())
        .first_or_fail()
        .await?;
    assert!(nginx.config.contains(&format!("root {}/public;", first.path)));
    assert!(!nginx.config.contains(&format!("root {}/public;", second.path)));

    Ok(())
}

#[laravel::test]
async fn git_deploy_creates_an_active_release(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;
    let repo = make_git_repo();

    app.post(format!("/websites/{}/deploy/git", website.id))
        .acting_as(&user)
        .form([("repo_url", repo.as_str())])
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    let releases = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .get()
        .await?;
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].status, "active");

    Ok(())
}

#[laravel::test]
async fn rollback_restores_a_previous_release(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let website = site(&user).await?;
    let repo = make_git_repo();

    app.post(format!("/websites/{}/deploy/git", website.id))
        .acting_as(&user)
        .form([("repo_url", repo.as_str())])
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    let first = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id))
        .first_or_fail()
        .await?;

    std::thread::sleep(std::time::Duration::from_secs(1));

    app.post(format!("/websites/{}/deploy/git", website.id))
        .acting_as(&user)
        .form([("repo_url", repo.as_str())])
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    app.post(format!("/websites/{}/releases/{}/rollback", website.id, first.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(&format!("/websites/{}/releases", website.id));

    let active = WebsiteRelease::query()
        .filter(WebsiteRelease::website_id.eq(website.id) & WebsiteRelease::status.eq("active"))
        .first_or_fail()
        .await?;
    assert_eq!(active.id, first.id);
    let website = Website::query().filter(Website::id.eq(website.id)).first_or_fail().await?;
    assert_eq!(website.document_root, "public");

    Ok(())
}
