use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{User, Website, WebsiteEnvironmentVariable, WebsitePolicy, WebsiteRuntimeSetting};
use crate::support::{access, audit, permissions};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveEnvironmentVariable {
    #[validate(required, max_length(150), regex(r"\A[A-Z][A-Z0-9_]*\z"))]
    key: String,
    value: Option<String>,
    #[serde(default)]
    is_secret: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveRuntimeSetting {
    #[validate(required, max_length(150), regex(r"\A[a-z][a-z0-9_.-]*\z"))]
    key: String,
    value: Option<String>,
    #[serde(default)]
    is_secret: bool,
}

async fn managed_website(user: &User, website_id: u64) -> laravel::Result<Website> {
    access::authorize(user, permissions::WEBSITES_MANAGE).await?;

    let Some(website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(user, &website).await? {
        return Err(laravel::abort(403));
    }

    Ok(website)
}

pub async fn store_environment_variable(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveEnvironmentVariable>,
) -> laravel::Result<Redirect> {
    let website = managed_website(&user, website_id).await?;

    let existing = WebsiteEnvironmentVariable::query()
        .filter(WebsiteEnvironmentVariable::website_id.eq(website.id) & WebsiteEnvironmentVariable::key.eq(&form.key))
        .first()
        .await?;

    match existing {
        Some(mut row) => {
            update!(row {
                value: form.value.as_deref(),
                is_secret: form.is_secret,
            })
            .await?;
        }
        None => {
            create!(WebsiteEnvironmentVariable {
                website_id: website.id,
                key: &form.key,
                value: form.value.as_deref(),
                is_secret: form.is_secret,
            })
            .await?;
        }
    }

    audit::record(
        Some(&user),
        "websites.environment_variable_saved",
        &format!("Saved environment variable on '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Variable {} was saved.", form.key)))
}

pub async fn destroy_environment_variable(
    user: Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    let Some(variable) = WebsiteEnvironmentVariable::query()
        .filter(WebsiteEnvironmentVariable::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, variable.website_id).await?;
    let key = variable.key.clone();
    variable.delete().await?;

    audit::record(
        Some(&user),
        "websites.environment_variable_deleted",
        &format!("Deleted environment variable '{}' on '{}'", key, website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Variable {} was removed.", key)))
}

pub async fn store_runtime_setting(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveRuntimeSetting>,
) -> laravel::Result<Redirect> {
    let website = managed_website(&user, website_id).await?;

    let existing = WebsiteRuntimeSetting::query()
        .filter(WebsiteRuntimeSetting::website_id.eq(website.id) & WebsiteRuntimeSetting::key.eq(&form.key))
        .first()
        .await?;

    match existing {
        Some(mut row) => {
            update!(row {
                value: form.value.as_deref(),
                is_secret: form.is_secret,
            })
            .await?;
        }
        None => {
            create!(WebsiteRuntimeSetting {
                website_id: website.id,
                key: &form.key,
                value: form.value.as_deref(),
                is_secret: form.is_secret,
            })
            .await?;
        }
    }

    audit::record(
        Some(&user),
        "websites.runtime_setting_saved",
        &format!("Saved runtime setting on '{}'", website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Setting {} was saved.", form.key)))
}

pub async fn destroy_runtime_setting(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(setting) = WebsiteRuntimeSetting::query()
        .filter(WebsiteRuntimeSetting::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let website = managed_website(&user, setting.website_id).await?;
    let key = setting.key.clone();
    setting.delete().await?;

    audit::record(
        Some(&user),
        "websites.runtime_setting_deleted",
        &format!("Deleted runtime setting '{}' on '{}'", key, website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Setting {} was removed.", key)))
}
