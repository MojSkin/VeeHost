use laravel::model::{create, update};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};
use veehost_protocol::random_hex;

use crate::models::{ApiToken, User};

pub const SCOPES: &[&str] = &["websites.read", "websites.manage", "billing.read"];

pub fn valid_scope(scope: &str) -> bool {
    SCOPES.contains(&scope)
}

pub fn parse_scopes(scopes: &str) -> Vec<String> {
    scopes
        .split(',')
        .map(str::trim)
        .filter(|scope| valid_scope(scope))
        .map(str::to_owned)
        .collect()
}

pub fn token_hash(raw: &str) -> String {
    let digest = Sha256::digest(raw.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Create a personal access token. Returns the model and the raw token (shown once).
pub async fn issue(
    user_id: u64,
    name: &str,
    scopes: &[String],
    expires_at: Option<Timestamp>,
) -> laravel::Result<(ApiToken, String)> {
    let raw = format!("vh_{}", random_hex(24));
    let hash = token_hash(&raw);
    let scopes_value = scopes.join(",");
    let token = create!(ApiToken {
        user_id,
        name,
        token_hash: hash.as_str(),
        scopes: scopes_value.as_str(),
        last_used_at: None::<Timestamp>,
        expires_at,
        revoked_at: None::<Timestamp>,
    })
    .await?;
    Ok((token, raw))
}

/// Validate a bearer token and return the token row and its user.
pub async fn authenticate(raw: &str) -> laravel::Result<Option<(ApiToken, User)>> {
    let raw = raw.trim();
    if raw.len() < 20 || raw.len() > 200 {
        return Ok(None);
    }
    let hash = token_hash(raw);
    let Some(mut token) = ApiToken::query()
        .filter(ApiToken::token_hash.eq(hash.as_str()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    if token.revoked_at.is_some() {
        return Ok(None);
    }
    let now: Timestamp = laravel::now().into();
    if let Some(expires_at) = token.expires_at
        && expires_at <= now
    {
        return Ok(None);
    }
    let Some(user) = User::query()
        .filter(User::id.eq(token.user_id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    update!(token { last_used_at: Some(now) }).await?;
    Ok(Some((token, user)))
}

pub fn has_scope(token: &ApiToken, scope: &str) -> bool {
    parse_scopes(&token.scopes).iter().any(|value| value == scope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_hashed_and_scopes_are_allowlisted() {
        let raw = "vh_test_token_value_1234567890";
        let hash = token_hash(raw);
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, raw);
        assert!(valid_scope("websites.read"));
        assert!(!valid_scope("admin.access"));
        assert_eq!(
            parse_scopes("websites.read,billing.read,unknown"),
            vec!["websites.read".to_owned(), "billing.read".to_owned()]
        );
    }
}
