use std::collections::HashSet;

use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{Translation, User};
use crate::support::{access, audit, locales, permissions, translations};

#[laravel::query]
pub struct TranslationFilters {
    pub locale: Option<String>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<TranslationFilters>) -> laravel::Result<Page> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    let available = locales::available().await?;
    let current = filters
        .locale
        .filter(|code| available.iter().any(|locale| &locale.code == code))
        .unwrap_or_else(|| {
            available
                .first()
                .map(|locale| locale.code.clone())
                .unwrap_or_else(|| "en".to_owned())
        });

    let rows = Translation::query()
        .filter(Translation::locale.eq(&current))
        .get()
        .await?;
    let overridden: HashSet<String> = rows.into_iter().map(|row| row.key).collect();

    let entries: Vec<serde_json::Value> = translations::dictionary(&current)
        .await?
        .into_iter()
        .map(|(key, value)| {
            let overridden = overridden.contains(&key);

            json!({ "key": key, "value": value, "overridden": overridden })
        })
        .collect();

    Ok(inertia::render(
        "Admin/Translations",
        props! {
            locales => available,
            currentLocale => current,
            entries => entries,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveTranslation {
    #[validate(required, max_length(16))]
    locale: String,
    #[validate(required, max_length(255))]
    key: String,
    #[validate(required)]
    value: String,
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<SaveTranslation>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    let available = locales::available().await?;

    if !available.iter().any(|locale| locale.code == form.locale) {
        invalid!(locale => "This language is not available.");
    }

    Translation::update_or_create(
        Translation::locale.eq(&form.locale) & Translation::key.eq(&form.key),
        create!(Translation { value: &form.value, .. }),
    )
    .await?;

    audit::record(
        Some(&user),
        "translations.updated",
        &format!("Saved translation for '{}' ({})", form.key, form.locale),
    )
    .await?;

    Ok(Redirect::to(format!("/admin/translations?locale={}", form.locale)).with("status", "Translation saved."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct BulkTranslations {
    #[validate(required, max_length(16))]
    locale: String,
    #[validate(required)]
    changes: String,
}

pub async fn store_bulk(user: Authenticated<User>, Valid(form): Valid<BulkTranslations>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    let available = locales::available().await?;

    if !available.iter().any(|locale| locale.code == form.locale) {
        invalid!(locale => "This language is not available.");
    }

    let changes: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&form.changes).unwrap_or_default();

    for (key, value) in &changes {
        Translation::update_or_create(
            Translation::locale.eq(&form.locale) & Translation::key.eq(key),
            create!(Translation { locale: &form.locale, key, value }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "translations.updated",
        &format!("Saved {} translation(s) for '{}'", changes.len(), form.locale),
    )
    .await?;

    Ok(Redirect::to(format!("/admin/translations?locale={}", form.locale))
        .with("status", "Translations saved."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RemoveTranslation {
    #[validate(required, max_length(16))]
    locale: String,
    #[validate(required, max_length(255))]
    key: String,
}

pub async fn destroy(user: Authenticated<User>, Valid(form): Valid<RemoveTranslation>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    Translation::query()
        .filter(Translation::locale.eq(&form.locale) & Translation::key.eq(&form.key))
        .delete()
        .await?;

    audit::record(
        Some(&user),
        "translations.removed",
        &format!("Removed translation override for '{}' ({})", form.key, form.locale),
    )
    .await?;

    Ok(Redirect::to(format!("/admin/translations?locale={}", form.locale)).with("status", "Override removed."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SaveLocale {
    #[validate(required, max_length(16))]
    code: String,
    #[validate(required, max_length(128))]
    name: String,
    #[validate(required)]
    calendar: String,
    #[validate(required)]
    direction: String,
}

pub async fn save_locale(user: Authenticated<User>, Valid(form): Valid<SaveLocale>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    let code = form.code.trim().to_lowercase();
    if !code
        .chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-' || character == '_')
        || code.is_empty()
    {
        invalid!(code => "The language code is not valid.");
    }

    if form.calendar != "jalali" && form.calendar != "gregorian" {
        invalid!(calendar => "The calendar is not valid.");
    }
    if form.direction != "rtl" && form.direction != "ltr" {
        invalid!(direction => "The writing direction is not valid.");
    }

    for (key, value) in [
        ("language_name", form.name.clone()),
        ("calendar", form.calendar.clone()),
        ("direction", form.direction.clone()),
    ] {
        Translation::update_or_create(
            Translation::locale.eq(&code) & Translation::key.eq(key),
            create!(Translation {
                locale: &code,
                key,
                value: &value,
            }),
        )
        .await?;
    }

    audit::record(
        Some(&user),
        "translations.locale_saved",
        &format!("Saved language '{} ({})'", form.name, code),
    )
    .await?;

    Ok(Redirect::to(format!("/admin/translations?locale={}", code))
        .with("status", "Language saved."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RemoveLocale {
    #[validate(required, max_length(16))]
    code: String,
}

pub async fn destroy_locale(user: Authenticated<User>, Valid(form): Valid<RemoveLocale>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::TRANSLATIONS_MANAGE).await?;

    if locales::is_file_backed(&form.code) {
        invalid!(code => "This language is defined by a file and cannot be deleted.");
    }

    Translation::query()
        .filter(Translation::locale.eq(&form.code))
        .delete()
        .await?;

    audit::record(
        Some(&user),
        "translations.locale_removed",
        &format!("Removed language '{}'", form.code),
    )
    .await?;

    Ok(Redirect::to("/admin/translations").with("status", "Language removed."))
}
