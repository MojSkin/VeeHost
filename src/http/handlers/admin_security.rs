use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{AdminPolicy, User};
use crate::support::{access, audit, permissions, settings};

#[laravel::input]
#[validate(authenticated)]
pub struct SavePolicy {
    min_length: Option<i64>,
    require_letter: Option<String>,
    require_number: Option<String>,
}

#[derive(Serialize)]
pub struct PolicyRow {
    pub min_length: i64,
    pub require_letter: bool,
    pub require_number: bool,
}

async fn require_admin(user: &User) -> laravel::Result<()> {
    user.authorize(AdminPolicy::access, ()).await?;
    access::authorize(user, permissions::SETTINGS_MANAGE).await
}

fn truthy(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1" | "true" | "on"))
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user).await?;
    let policy = settings::password_policy().await?;

    Ok(inertia::render(
        "Admin/Security",
        props! {
            policy => PolicyRow {
                min_length: policy.min_length,
                require_letter: policy.require_letter,
                require_number: policy.require_number,
            },
            canManage => access::has_permission(&user, permissions::SETTINGS_MANAGE).await?,
        },
    ))
}

pub async fn update(user: Authenticated<User>, Valid(form): Valid<SavePolicy>) -> laravel::Result<Redirect> {
    require_admin(&user).await?;

    let defaults = settings::PasswordPolicy::default();
    let min_length = form.min_length.unwrap_or(defaults.min_length);
    if !(settings::MIN_PASSWORD_LENGTH..=settings::MAX_PASSWORD_LENGTH).contains(&min_length) {
        let mut errors = InvalidInput::new();
        errors.add(
            "min_length",
            "The minimum password length must be between 8 and 128 characters.",
        );
        return Err(errors.into());
    }

    let require_letter = truthy(form.require_letter.as_deref());
    let require_number = truthy(form.require_number.as_deref());

    settings::set(settings::PASSWORD_MIN_LENGTH, &min_length.to_string()).await?;
    settings::set(
        settings::PASSWORD_REQUIRE_LETTER,
        if require_letter { "1" } else { "0" },
    )
    .await?;
    settings::set(
        settings::PASSWORD_REQUIRE_NUMBER,
        if require_number { "1" } else { "0" },
    )
    .await?;

    audit::record(
        Some(&user),
        "security.policy_updated",
        &format!(
            "Updated password policy: minimum {} characters, letters {}, numbers {}",
            min_length,
            if require_letter { "required" } else { "optional" },
            if require_number { "required" } else { "optional" }
        ),
    )
    .await?;

    Ok(Redirect::to("/admin/security").with("status", "Password policy was updated."))
}
