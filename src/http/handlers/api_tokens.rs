use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{ApiToken, User};
use crate::support::{api_tokens as token_support, audit};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateTokenForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[serde(default)]
    pub scopes: Vec<String>,
}

#[derive(Serialize)]
pub struct TokenRow {
    pub id: u64,
    pub name: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<String>,
    pub expires_at: Option<String>,
    pub revoked: bool,
    pub created_at: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::id.desc())
        .get()
        .await?;
    let rows: Vec<TokenRow> = tokens
        .into_iter()
        .map(|token| TokenRow {
            id: token.id,
            name: token.name,
            scopes: token_support::parse_scopes(&token.scopes),
            last_used_at: token.last_used_at.map(|value| value.to_string()),
            expires_at: token.expires_at.map(|value| value.to_string()),
            revoked: token.revoked_at.is_some(),
            created_at: token.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Settings/Tokens",
        props! {
            tokens => rows,
            availableScopes => token_support::SCOPES,
        },
    ))
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<CreateTokenForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim();
    if name.is_empty() {
        return Err(laravel::abort_with(422, "The token name is required."));
    }
    let scopes: Vec<String> = form
        .scopes
        .into_iter()
        .map(|scope| scope.trim().to_owned())
        .filter(|scope| token_support::valid_scope(scope))
        .collect();
    let mut unique = scopes.clone();
    unique.sort();
    unique.dedup();
    if unique.is_empty() {
        return Err(laravel::abort_with(422, "Choose at least one scope for the token."));
    }

    let (_token, raw) = token_support::issue(user.id, name, &unique, None::<Timestamp>).await?;
    audit::record(
        Some(&user),
        "api_tokens.created",
        &format!("Created API token '{}' with scopes {}", name, unique.join(",")),
    )
    .await?;

    Ok(Redirect::to("/settings/tokens")
        .with("status", format!("New API token (copy it now): {raw}")))
}

pub async fn revoke(user: Authenticated<User>, Params(token_id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(mut token) = ApiToken::query()
        .filter(ApiToken::id.eq(token_id) & ApiToken::user_id.eq(user.id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };
    if token.revoked_at.is_none() {
        update!(token { revoked_at: Some(laravel::now()) }).await?;
        audit::record(
            Some(&user),
            "api_tokens.revoked",
            &format!("Revoked API token '{}'", token.name),
        )
        .await?;
    }
    Ok(Redirect::to("/settings/tokens").with("status", "API token was revoked."))
}
