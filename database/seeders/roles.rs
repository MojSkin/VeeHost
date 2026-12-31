use std::collections::HashMap;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Permission, Role};
use crate::support::permissions as catalog;

#[seeder]
pub async fn roles() -> laravel::Result<()> {
    for definition in catalog::CATALOG {
        Permission::update_or_create(
            Permission::name.eq(definition.name),
            create!(Permission {
                label: definition.label,
                group_name: definition.group_name,
                ..
            }),
        )
        .await?;
    }

    let admin = Role::update_or_create(
        Role::name.eq(catalog::ADMIN_ROLE),
        create!(Role {
            label: "Administrator",
            description: Some("Full access to every part of the control plane.".to_owned()),
            is_system: true,
            ..
        }),
    )
    .await?;

    let super_admin = Role::update_or_create(
        Role::name.eq(catalog::SUPER_ADMIN_ROLE),
        create!(Role {
            label: "Super administrator",
            description: Some("Protected role with every permission.".to_owned()),
            is_system: true,
            ..
        }),
    )
    .await?;

    let customer = Role::update_or_create(
        Role::name.eq(catalog::CUSTOMER_ROLE),
        create!(Role {
            label: "Customer",
            description: Some("Manages their own websites, databases and backups.".to_owned()),
            is_system: true,
            ..
        }),
    )
    .await?;

    let reseller = Role::update_or_create(
        Role::name.eq(catalog::RESELLER_ROLE),
        create!(Role {
            label: "Reseller",
            description: Some("Manages customer tenants, websites, domains and billing.".to_owned()),
            is_system: true,
            ..
        }),
    )
    .await?;

    let permissions = Permission::query().get().await?;
    let ids: HashMap<&str, u64> = permissions
        .iter()
        .map(|permission| (permission.name.as_str(), permission.id))
        .collect();

    let admin_ids: Vec<u64> = catalog::CATALOG
        .iter()
        .filter_map(|definition| ids.get(definition.name).copied())
        .collect();
    admin.permissions().sync(&admin_ids).await?;
    super_admin.permissions().sync(&admin_ids).await?;

    let customer_ids: Vec<u64> = catalog::CUSTOMER_PERMISSIONS
        .iter()
        .filter_map(|name| ids.get(*name).copied())
        .collect();
    customer.permissions().sync(&customer_ids).await?;

    let reseller_ids: Vec<u64> = catalog::RESELLER_PERMISSIONS
        .iter()
        .filter_map(|name| ids.get(*name).copied())
        .collect();
    reseller.permissions().sync(&reseller_ids).await?;

    Ok(())
}
