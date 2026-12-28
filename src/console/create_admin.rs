use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::{Role, User};
use crate::support::permissions as catalog;

/// Create an administrator account, or grant administrator access to an existing account.
#[command("veehost:create-admin")]
pub async fn create_admin(
    /// The email address of the administrator.
    email: String,
    /// The display name used when a new account is created.
    #[arg(long)]
    name: Option<String>,
    /// The password used when a new account is created.
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let email = email.trim().to_lowercase();
    let role = Role::query()
        .filter(Role::name.eq(catalog::ADMIN_ROLE))
        .first_or_fail()
        .await?;

    let user = match User::query().filter(User::email.eq(&email)).first().await? {
        Some(user) => user,
        None => {
            let Some(password) = password else {
                console.error("A new account needs a password. Pass it with --password.");

                return Ok(());
            };

            let name = name.unwrap_or_else(|| email.split('@').next().unwrap_or("Administrator").to_owned());

            create!(User {
                name: &name,
                email: &email,
                password: &password,
            })
            .await?
        }
    };

    user.roles().attach_missing([role.id]).await?;

    console.success(format!("Administrator access granted to {email}."));

    Ok(())
}
