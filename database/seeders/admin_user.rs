use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Role, User};
use crate::support::permissions as catalog;

#[seeder]
pub async fn admin_user() -> laravel::Result<()> {
    crate::seeders::roles().await?;

    let email = "mojtaba.meskin@gmail.com";
    let name = "Mojtaba Meskin";
    let password = "P@ssw0rd";

    let role = Role::query()
        .filter(Role::name.eq(catalog::SUPER_ADMIN_ROLE))
        .first_or_fail()
        .await?;

    let user = match User::query().filter(User::email.eq(email)).first().await? {
        Some(user) => user,
        None => {
            create!(User {
                name: name,
                email: email,
                password: password,
                email_verified_at: laravel::now(),
            })
            .await?
        }
    };

    user.roles().attach_missing([role.id]).await?;

    Ok(())
}
