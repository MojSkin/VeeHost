mod admin_user;
mod roles;
mod runtime_profiles;

use laravel::db::seeder;

pub use admin_user::admin_user;
pub use roles::roles;
pub use runtime_profiles::runtime_profiles;

/// Seed the data every environment needs: roles, permissions and runtime profiles.
#[seeder]
pub async fn base() -> laravel::Result<()> {
    roles().await?;
    runtime_profiles().await?;

    Ok(())
}
