use app::models::{Node, NodeJob, Role, Tenant, User};
use app::support::permissions as catalog;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn nodes_can_be_stored_and_filtered_by_status(app: Application) -> laravel::Result<()> {
    let _ = &app;

    create!(Node {
        name: "node-eu-1",
        hostname: Some("eu1.example.com".to_owned()),
        ip_address: Some("203.0.113.10".to_owned()),
        status: "online",
        last_seen_at: Some(laravel::now()),
    })
    .await?;

    create!(Node {
        name: "node-eu-2",
        hostname: None,
        ip_address: None,
        status: "pending",
        last_seen_at: None,
    })
    .await?;

    let online = Node::query().filter(Node::status.eq("online")).get().await?;

    assert_eq!(online.len(), 1);
    assert_eq!(online[0].name, "node-eu-1");
    assert_eq!(Node::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn tenants_track_their_members(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;

    let tenant = create!(Tenant {
        parent_id: None,
        name: "Acme Hosting",
        slug: "acme-hosting",
        owner_id: Some(owner.id),
        status: "active",
    })
    .await?;

    tenant.users().attach(owner.id).await?;
    tenant.users().attach(member.id).await?;

    let users = tenant.users().get().await?;

    assert_eq!(users.len(), 2);
    assert_eq!(
        Tenant::query().filter(Tenant::slug.eq("acme-hosting")).count().await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn node_jobs_queue_work_for_a_node(app: Application) -> laravel::Result<()> {
    let _ = &app;

    let node = create!(Node {
        name: "node-queue",
        hostname: None,
        ip_address: None,
        status: "online",
        last_seen_at: None,
    })
    .await?;

    let job = create!(NodeJob {
        node_id: node.id,
        kind: "discovery.run",
        payload: Some("{\"depth\":1}".to_owned()),
        output: None,
        error: None,
        idempotency_key: Some("discovery-1".to_owned()),
        signature: None,
        status: "pending",
        max_attempts: 3,
        available_at: None,
        completed_at: None,
        ..
    })
    .await?;

    assert_eq!(job.kind, "discovery.run");
    assert_eq!(job.attempts, 0);
    assert_eq!(job.node_id, node.id);
    assert_eq!(
        NodeJob::query()
            .filter(NodeJob::node_id.eq(node.id) & NodeJob::status.eq("pending"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn infrastructure_permissions_are_in_the_catalog_and_given_to_administrators(
    app: Application,
) -> laravel::Result<()> {
    let _ = &app;
    let names: Vec<&str> = catalog::CATALOG.iter().map(|definition| definition.name).collect();

    for permission in [
        catalog::NODES_VIEW,
        catalog::NODES_MANAGE,
        catalog::TENANTS_VIEW,
        catalog::TENANTS_MANAGE,
    ] {
        assert!(names.contains(&permission), "missing permission {permission}");
    }

    let admin = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;
    let permissions = admin.permissions().get().await?;
    let admin_names: Vec<&str> = permissions.iter().map(|permission| permission.name.as_str()).collect();

    assert!(admin_names.contains(&catalog::NODES_MANAGE));
    assert!(admin_names.contains(&catalog::TENANTS_MANAGE));

    let customer = Role::query()
        .filter(Role::name.eq(catalog::CUSTOMER_ROLE))
        .first_or_fail()
        .await?;
    let customer_permissions = customer.permissions().get().await?;

    assert!(
        !customer_permissions
            .iter()
            .any(|permission| permission.name == catalog::NODES_MANAGE)
    );

    Ok(())
}
