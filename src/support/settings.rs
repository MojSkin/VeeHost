use laravel::model::{create, update};
use laravel::validation::InvalidInput;

use crate::models::Setting;

pub const PASSWORD_MIN_LENGTH: &str = "security.password_min_length";
pub const PASSWORD_REQUIRE_LETTER: &str = "security.password_require_letter";
pub const PASSWORD_REQUIRE_NUMBER: &str = "security.password_require_number";

pub const MIN_PASSWORD_LENGTH: i64 = 8;
pub const MAX_PASSWORD_LENGTH: i64 = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordPolicy {
    pub min_length: i64,
    pub require_letter: bool,
    pub require_number: bool,
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self {
            min_length: MIN_PASSWORD_LENGTH,
            require_letter: true,
            require_number: false,
        }
    }
}

pub async fn get(key: &str) -> laravel::Result<Option<String>> {
    Ok(Setting::query()
        .filter(Setting::key.eq(key))
        .first()
        .await?
        .map(|setting| setting.value))
}

pub async fn set(key: &str, value: &str) -> laravel::Result<()> {
    match Setting::query().filter(Setting::key.eq(key)).first().await? {
        Some(mut setting) => {
            update!(setting { value }).await?;
        }
        None => {
            create!(Setting { key, value }).await?;
        }
    }
    Ok(())
}

fn truthy(value: Option<String>) -> bool {
    matches!(value.as_deref().map(str::trim), Some("1" | "true" | "on"))
}

pub async fn password_policy() -> laravel::Result<PasswordPolicy> {
    let defaults = PasswordPolicy::default();
    let min_length = get(PASSWORD_MIN_LENGTH)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|value| (MIN_PASSWORD_LENGTH..=MAX_PASSWORD_LENGTH).contains(value))
        .unwrap_or(defaults.min_length);
    let require_letter = match get(PASSWORD_REQUIRE_LETTER).await? {
        Some(value) => truthy(Some(value)),
        None => defaults.require_letter,
    };
    let require_number = match get(PASSWORD_REQUIRE_NUMBER).await? {
        Some(value) => truthy(Some(value)),
        None => defaults.require_number,
    };

    Ok(PasswordPolicy {
        min_length,
        require_letter,
        require_number,
    })
}

pub fn validate_password(password: &str, policy: &PasswordPolicy) -> Result<(), String> {
    if (password.chars().count() as i64) < policy.min_length {
        return Err(format!(
            "The password must be at least {} characters.",
            policy.min_length
        ));
    }
    if policy.require_letter && !password.chars().any(|character| character.is_alphabetic()) {
        return Err("The password must contain at least one letter.".to_owned());
    }
    if policy.require_number && !password.chars().any(|character| character.is_numeric()) {
        return Err("The password must contain at least one number.".to_owned());
    }
    Ok(())
}

/// Validate a new password against the configured policy, returning a validation error when it fails.
pub async fn enforce_password(password: &str) -> laravel::Result<()> {
    let policy = password_policy().await?;
    if let Err(message) = validate_password(password, &policy) {
        let mut errors = InvalidInput::new();
        errors.add("password", message.as_str());
        return Err(errors.into());
    }
    Ok(())
}
