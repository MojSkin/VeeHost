use std::fs;
use std::path::PathBuf;

use app::models::{AuditLog, Role, Tenant, User, Website, WebsiteRelease};
use app::support::{deployments, file_manager};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::sync::Mutex;

static FILES_LOCK: Mutex<()> = Mutex::const_new(());
const TEST_BASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-files");

async fn customer() -> laravel::Result<User> {
    let user = User::factory().create().await?;
    let role = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    user.roles().attach(role.id).await?;
    Ok(user)
}

async fn site(user: &User) -> laravel::Result<Website> {
    let tenant = create!(Tenant {
        parent_id: None,
        name: "File Manager Tenant",
        slug: format!("file-manager-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: "File Manager Site",
        slug: format!("file-manager-site-{}", user.id),
        primary_domain: Some(format!("files-{}.example.com", user.id)),
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await
}

fn host_path(website: &Website, relative: &str) -> PathBuf {
    let logical = file_manager::resolve_inside(&file_manager::site_root(website), relative).expect("safe path");
    PathBuf::from(file_manager::host_path(Some(TEST_BASE), &logical))
}

fn write_host_file(website: &Website, relative: &str, content: &str) {
    let path = host_path(website, relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write test file");
}

fn reset_test_files() {
    let _ = fs::remove_dir_all(TEST_BASE);
}

#[laravel::test]
async fn websites_files_can_be_browsed_and_hidden_or_private_files_are_blocked(
    app: Application,
) -> laravel::Result<()> {
    let _guard = FILES_LOCK.lock().await;
    reset_test_files();

    let user = customer().await?;
    let website = site(&user).await?;

    write_host_file(&website, "public/index.html", "<h1>Hello</h1>");
    write_host_file(&website, "public/assets/app.css", "body {}");
    write_host_file(&website, "public/leak.sqlite", "sqlite-data");
    write_host_file(&website, "storage/data.sqlite", "private-sqlite");
    write_host_file(&website, ".env", "SECRET=top-secret");

    app.get(format!("/websites/{}/files", website.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Files/Index")
        .has_count("entries", 2)
        .has("website.id");

    app.get(format!("/websites/{}/files?path=public", website.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Files/Index")
        .has_count("entries", 2);

    let page = app
        .get(format!("/websites/{}/files?path=public/index.html", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(
        page.prop("file.content").and_then(|value| value.as_str()),
        Some("<h1>Hello</h1>")
    );
    assert_eq!(page.prop("file.editable").and_then(|value| value.as_bool()), Some(true));

    let page = app
        .get(format!("/websites/{}/files?path=storage/data.sqlite", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(
        page.prop("file.content").and_then(|value| value.as_str()),
        Some("private-sqlite")
    );

    app.get(format!("/websites/{}/files?path=.env", website.id))
        .acting_as(&user)
        .await
        .assert_status(403);

    app.get(format!("/websites/{}/files?path=public/leak.sqlite", website.id))
        .acting_as(&user)
        .await
        .assert_status(403);

    app.get(format!("/websites/{}/files?path=../secret", website.id))
        .acting_as(&user)
        .await
        .assert_status(422);

    app.get(format!("/websites/{}/files?path=public/missing.txt", website.id))
        .acting_as(&user)
        .await
        .assert_status(404);

    reset_test_files();
    Ok(())
}

#[laravel::test]
async fn website_files_can_be_edited_safely_with_path_checks_and_audit(app: Application) -> laravel::Result<()> {
    let _guard = FILES_LOCK.lock().await;
    reset_test_files();

    let user = customer().await?;
    let website = site(&user).await?;

    write_host_file(&website, "public/index.html", "<h1>Old</h1>");
    write_host_file(&website, ".env", "SECRET=old");
    fs::create_dir_all(host_path(&website, "public")).expect("create public");
    fs::create_dir_all(host_path(&website, "storage")).expect("create storage");

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "public/index.html"), ("content", "<h1>Updated</h1>")])
        .await
        .assert_redirect_to(format!("/websites/{}/files?path=public", website.id));
    assert_eq!(
        fs::read_to_string(host_path(&website, "public/index.html")).expect("read updated file"),
        "<h1>Updated</h1>"
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "public/app.js"), ("content", "console.log(1);")])
        .await
        .assert_redirect_to(format!("/websites/{}/files?path=public", website.id));
    assert_eq!(
        fs::read_to_string(host_path(&website, "public/app.js")).expect("read new file"),
        "console.log(1);"
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "robots.txt"), ("content", "User-agent: *")])
        .await
        .assert_redirect_to(format!("/websites/{}/files", website.id));
    assert!(host_path(&website, "robots.txt").exists());

    // Traversal, hidden secrets, and private files inside the document root are rejected.
    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", "../outside.txt"), ("content", "nope")])
        .await
        .assert_redirect_back_with_errors(&["path"]);
    let current = host_path(&website, ".");
    assert!(!current.parent().expect("site base").join("outside.txt").exists());

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", ".env"), ("content", "SECRET=changed")])
        .await
        .assert_redirect_back_with_errors(&["path"]);
    assert_eq!(
        fs::read_to_string(host_path(&website, ".env")).expect("read env"),
        "SECRET=old"
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", "public/.env"), ("content", "SECRET=changed")])
        .await
        .assert_redirect_back_with_errors(&["path"]);
    assert!(!host_path(&website, "public/.env").exists());

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", "public/data.sqlite"), ("content", "nope")])
        .await
        .assert_redirect_back_with_errors(&["path"]);
    assert!(!host_path(&website, "public/data.sqlite").exists());

    // Private data files are allowed outside the document root.
    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "storage/data.sqlite"), ("content", "private-sqlite")])
        .await
        .assert_redirect_to(format!("/websites/{}/files?path=storage", website.id));
    assert_eq!(
        fs::read_to_string(host_path(&website, "storage/data.sqlite")).expect("read sqlite file"),
        "private-sqlite"
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", "public"), ("content", "nope")])
        .await
        .assert_redirect_back_with_errors(&["path"]);

    let big = "a".repeat(file_manager::MAX_TEXT_BYTES as usize + 1);
    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .from("/websites")
        .form([("path", "public/big.txt"), ("content", big.as_str())])
        .await
        .assert_redirect_back_with_errors(&["content"]);
    assert!(!host_path(&website, "public/big.txt").exists());

    let audit = AuditLog::query()
        .filter(AuditLog::action.eq("files.saved"))
        .get()
        .await?;
    assert!(!audit.is_empty());
    assert!(audit.iter().all(|entry| {
        !entry
            .description
            .as_deref()
            .unwrap_or_default()
            .contains("<h1>Updated</h1>")
    }));
    assert!(audit.iter().any(|entry| {
        entry
            .description
            .as_deref()
            .unwrap_or_default()
            .contains("public/index.html")
    }));

    reset_test_files();
    Ok(())
}

#[laravel::test]
async fn local_file_manager_falls_back_to_the_active_release_when_no_mirror_exists(
    app: Application,
) -> laravel::Result<()> {
    let _guard = FILES_LOCK.lock().await;
    reset_test_files();

    let user = customer().await?;
    let website = site(&user).await?;

    // The configured mirror folder for this site does not exist, so the file manager must use
    // the active release on local disk.
    let release_dir = deployments::release_root(website.tenant_id, website.id).join("release-fallback");
    let release_file = release_dir.join("public/index.html");
    fs::create_dir_all(release_file.parent().expect("release public dir")).expect("create release dir");
    fs::write(&release_file, "<h1>From release</h1>").expect("write release file");

    create!(WebsiteRelease {
        website_id: website.id,
        version: "release-fallback",
        path: release_dir.to_string_lossy().to_string(),
        commit_hash: None,
        status: "active",
        deployed_at: Some(laravel::now()),
    })
    .await?;

    let page = app
        .get(format!("/websites/{}/files?path=public/index.html", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(
        page.prop("file.content").and_then(|value| value.as_str()),
        Some("<h1>From release</h1>")
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "public/index.html"), ("content", "<h1>Updated release</h1>")])
        .await
        .assert_redirect_to(format!("/websites/{}/files?path=public", website.id));
    assert_eq!(fs::read_to_string(&release_file).expect("read updated release file"), "<h1>Updated release</h1>");

    let _ = fs::remove_dir_all(release_dir);
    reset_test_files();
    Ok(())
}

#[laravel::test(app = app::testing::without_file_manager_root)]
async fn local_file_manager_reads_and_writes_the_active_release_when_root_is_unset(
    app: Application,
) -> laravel::Result<()> {
    let _guard = FILES_LOCK.lock().await;

    let user = customer().await?;
    let website = site(&user).await?;

    let release_dir = deployments::release_root(website.tenant_id, website.id).join("release-unset-root");
    let release_file = release_dir.join("public/index.html");
    fs::create_dir_all(release_file.parent().expect("release public dir")).expect("create release dir");
    fs::write(&release_file, "<h1>Active release file</h1>").expect("write release file");
    fs::write(release_dir.join("release-note.txt"), "release root file").expect("write root file");

    create!(WebsiteRelease {
        website_id: website.id,
        version: "release-unset-root",
        path: release_dir.to_string_lossy().to_string(),
        commit_hash: None,
        status: "active",
        deployed_at: Some(laravel::now()),
    })
    .await?;

    // The folder listing comes from the active release root on local disk.
    app.get(format!("/websites/{}/files", website.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Files/Index")
        .has_count("entries", 2);

    let page = app
        .get(format!("/websites/{}/files?path=public/index.html", website.id))
        .acting_as(&user)
        .await
        .assert_inertia();
    assert_eq!(
        page.prop("file.content").and_then(|value| value.as_str()),
        Some("<h1>Active release file</h1>")
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "public/index.html"), ("content", "<h1>Saved to release</h1>")])
        .await
        .assert_redirect_to(format!("/websites/{}/files?path=public", website.id));
    assert_eq!(
        fs::read_to_string(&release_file).expect("read updated release file"),
        "<h1>Saved to release</h1>"
    );

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&user)
        .form([("path", "release-note.txt"), ("content", "updated root file")])
        .await
        .assert_redirect_to(format!("/websites/{}/files", website.id));
    assert_eq!(
        fs::read_to_string(release_dir.join("release-note.txt")).expect("read updated root file"),
        "updated root file"
    );

    let _ = fs::remove_dir_all(release_dir);
    Ok(())
}

#[laravel::test]
async fn other_customers_cannot_browse_or_edit_website_files(app: Application) -> laravel::Result<()> {
    let _guard = FILES_LOCK.lock().await;
    reset_test_files();

    let owner = customer().await?;
    let stranger = customer().await?;
    let website = site(&owner).await?;
    write_host_file(&website, "public/index.html", "<h1>Owner</h1>");

    app.get(format!("/websites/{}/files", website.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.get(format!("/websites/{}/files?path=public/index.html", website.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.post(format!("/websites/{}/files/write", website.id))
        .acting_as(&stranger)
        .form([("path", "public/index.html"), ("content", "<h1>Hijacked</h1>")])
        .await
        .assert_forbidden();

    assert_eq!(
        fs::read_to_string(host_path(&website, "public/index.html")).expect("read owner file"),
        "<h1>Owner</h1>"
    );

    reset_test_files();
    Ok(())
}
