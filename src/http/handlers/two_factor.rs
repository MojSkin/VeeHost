use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::{auth, dashboard};
use crate::models::User;
use crate::support::audit;

#[laravel::auth::page(two_factor_challenge)]
pub async fn show_challenge(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        return Ok(redirect!(auth::show_login).into_response());
    }

    Ok(inertia::render("Auth/TwoFactorChallenge", props! { "recovery" => false }).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required)]
    code: Password,
}

pub async fn challenge(
    auth: Auth<User>,
    two_factor: TwoFactor<User>,
    Valid(form): Valid<Challenge>,
) -> laravel::Result<Redirect> {
    two_factor.challenge(&form.code).await?;

    if let Some(user) = auth.user().await? {
        audit::record(Some(&user), "auth.login", "Signed in with two-factor authentication").await?;
    }

    Ok(Redirect::intended(dashboard::show, ()))
}
