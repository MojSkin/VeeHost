use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::validation::invalid;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::{access, audit, permissions, settings};

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

pub async fn login(auth: Auth<User>, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let user = auth
        .attempt(&form.email, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(5))
        .await?;

    if !access::has_permission(&user, permissions::ADMIN_ACCESS).await?
        && access::user_has_suspended_tenant(&user).await?
    {
        auth.logout().await?;
        invalid!(email => "This account is suspended.");
    }

    audit::record(Some(&user), "auth.login", "Signed in with password").await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn show_register() -> Page {
    inertia::render("Auth/Register", props! {})
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn register(auth: Auth<User>, Valid(form): Valid<Register>) -> laravel::Result<Redirect> {
    settings::enforce_password(form.password.as_ref()).await?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    audit::record(Some(&user), "auth.registered", "Registered a new account").await?;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    let actor = auth.user().await?;

    auth.logout().await?;
    inertia::clear_history()?;

    if let Some(actor) = &actor {
        audit::record(Some(actor), "auth.logout", "Signed out").await?;
    }

    Ok(Redirect::to("/"))
}
