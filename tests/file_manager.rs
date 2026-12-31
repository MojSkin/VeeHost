use app::models::{Tenant, Website};
use app::support::file_manager;
use app::support::web_server;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn file_manager_root_is_the_active_site_directory(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Files Tenant",
        slug: "files-tenant",
        owner_id: None,
        status: "active",
    })
    .await?;

    let site = create!(Website {
        tenant_id: tenant.id,
        name: "Files Site",
        slug: "files-site",
        website_type: "static",
        document_root: "public",
        status: "pending",
    })
    .await?;

    let root = file_manager::site_root(&site);
    assert_eq!(root, format!("{}/current", web_server::site_base_path(&site)));

    let resolved = file_manager::resolve_inside(&root, "public/index.html").expect("safe path");
    assert!(resolved.starts_with(&root));

    assert!(file_manager::resolve_inside(&root, "../../../etc/passwd").is_none());
    assert!(file_manager::resolve_inside(&root, "/etc/passwd").is_none());

    assert!(file_manager::path_allowed(&site, "public/assets/app.css"));
    assert!(file_manager::path_allowed(&site, "storage/data.sqlite"));
    assert!(!file_manager::path_allowed(&site, "public/data.sqlite"));
    assert!(!file_manager::path_allowed(&site, ".env"));
    assert!(!file_manager::path_allowed(&site, "public/.env"));
    assert!(!file_manager::path_allowed(&site, "../secret"));

    assert!(file_manager::is_inside_document_root(&site, "public/index.html"));
    assert!(!file_manager::is_inside_document_root(&site, "config/app.php"));

    Ok(())
}
