use app::models::{Database, DatabaseBackupSchedule, Role, Tenant, User, Website};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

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
        name: format!("Schedule Tenant {}", user.id),
        slug: format!("schedule-tenant-{}", user.id),
        owner_id: Some(user.id),
        status: "active",
    })
    .await?;

    create!(Website {
        tenant_id: tenant.id,
        owner_id: Some(user.id),
        name: format!("Schedule Site {}", user.id),
        slug: format!("schedule-site-{}", user.id),
        primary_domain: Some(format!("schedule-{}.example.com", user.id)),
        website_type: "laravel",
        document_root: "public",
        status: "active",
    })
    .await
}

#[laravel::test]
async fn database_backup_schedule_can_be_configured(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/backup-schedule", database.id))
        .acting_as(&user)
        .form([("frequency", "weekly"), ("retention", "14")])
        .await
        .assert_redirect_to("/databases");

    let schedule = DatabaseBackupSchedule::query()
        .filter(DatabaseBackupSchedule::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(schedule.frequency, "weekly");
    assert_eq!(schedule.retention, 14);
    assert!(schedule.enabled);

    // Update existing schedule.
    app.post(format!("/databases/{}/backup-schedule", database.id))
        .acting_as(&user)
        .form([("frequency", "daily"), ("retention_count", "3")])
        .await
        .assert_redirect_to("/databases");

    let schedule = DatabaseBackupSchedule::query()
        .filter(DatabaseBackupSchedule::database_id.eq(database.id))
        .first_or_fail()
        .await?;
    assert_eq!(schedule.frequency, "daily");
    assert_eq!(schedule.retention, 3);

    // Stranger is forbidden.
    let stranger = customer().await?;
    app.post(format!("/databases/{}/backup-schedule", database.id))
        .acting_as(&stranger)
        .form([("frequency", "daily"), ("retention", "3")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn invalid_backup_schedule_is_rejected(app: Application) -> laravel::Result<()> {
    let user = customer().await?;
    let website = site(&user).await?;

    app.post(format!("/websites/{}/databases", website.id))
        .acting_as(&user)
        .form([("name", "app"), ("engine", "postgresql")])
        .await
        .assert_redirect_to("/databases");

    let database = Database::query()
        .filter(Database::website_id.eq(website.id) & Database::name.eq("app"))
        .first_or_fail()
        .await?;

    app.post(format!("/databases/{}/backup-schedule", database.id))
        .acting_as(&user)
        .from("/databases")
        .form([("frequency", "hourly"), ("retention", "3")])
        .await
        .assert_redirect_back_with_errors(&["frequency"]);

    Ok(())
}
