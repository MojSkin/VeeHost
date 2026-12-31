use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::{audit, settings};

pub async fn show(user: Authenticated<User>, two_factor: TwoFactor<User>) -> laravel::Result<Page> {
    let setup = match two_factor.pending()? {
        Some(pending) => {
            let qr_code = pending.qr_code_svg()?;

            Some(json!({ "qrCode": qr_code, "key": pending.secret() }))
        }
        None => None,
    };

    let recovery_codes = user.two_factor.as_ref().map(|credentials| credentials.recovery_codes());

    Ok(inertia::render(
        "Settings/Security",
        props! {
            twoFactorEnabled => user.has_two_factor(),
            setup => setup,
            recoveryCodes => recovery_codes,
        },
    ))
}

pub async fn enable(two_factor: TwoFactor<User>, request: Request) -> laravel::Result<Redirect> {
    two_factor.enable().await?;

    if let Some(user) = request.user().await? {
        audit::record(Some(&user), "security.two_factor_enabled", "Started two-factor setup").await?;
    }

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactor {
    #[validate(required)]
    code: Password,
}

pub async fn confirm(
    user: Authenticated<User>,
    two_factor: TwoFactor<User>,
    Valid(form): Valid<ConfirmTwoFactor>,
) -> laravel::Result<Redirect> {
    two_factor.confirm(&form.code).await?;

    audit::record(
        Some(&user),
        "security.two_factor_confirmed",
        "Enabled two-factor authentication",
    )
    .await?;

    Ok(Redirect::back())
}

pub async fn regenerate_recovery_codes(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.regenerate_recovery_codes().await?;

    Ok(Redirect::back())
}

pub async fn disable(two_factor: TwoFactor<User>, request: Request) -> laravel::Result<Redirect> {
    two_factor.disable().await?;

    if let Some(user) = request.user().await? {
        audit::record(
            Some(&user),
            "security.two_factor_disabled",
            "Disabled two-factor authentication",
        )
        .await?;
    }

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn update_password(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    settings::enforce_password(form.password.as_ref()).await?;

    auth.update_password(&form.password).await?;

    if let Some(user) = auth.user().await? {
        audit::record(Some(&user), "security.password_updated", "Changed account password").await?;
    }

    Ok(Redirect::back().with("status", "Password updated."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct LogoutOtherDevices {
    #[validate(required)]
    password: Password,
}

pub async fn logout_other_devices(
    auth: Auth<User>,
    Valid(form): Valid<LogoutOtherDevices>,
) -> laravel::Result<Redirect> {
    auth.logout_other_devices(&form.password).await?;

    if let Some(user) = auth.user().await? {
        audit::record(
            Some(&user),
            "security.other_devices_signed_out",
            "Signed out other sessions",
        )
        .await?;
    }

    Ok(Redirect::back().with("status", "You are now signed out on your other devices."))
}

#[laravel::auth::page(confirm_password)]
pub async fn show_confirm_password() -> Page {
    inertia::render("Auth/ConfirmPassword", props! {})
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required)]
    password: Password,
}

pub async fn confirm_password(auth: Auth<User>, Valid(form): Valid<ConfirmPassword>) -> laravel::Result<Redirect> {
    auth.confirm_password(&form.password).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
