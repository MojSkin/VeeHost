use std::collections::BTreeMap;
use std::path::Path;

use laravel::config;
use serde::Serialize;

use crate::models::Translation;

#[derive(Debug, Clone, Serialize)]
pub struct Locale {
    pub code: String,
    pub name: String,
    pub direction: String,
    pub calendar: String,
    pub file_backed: bool,
}

pub struct Definition {
    pub code: &'static str,
    pub name: &'static str,
}

pub fn direction(code: &str) -> &'static str {
    let language = code.split(['-', '_']).next().unwrap_or(code).to_lowercase();

    if matches!(language.as_str(), "ar" | "fa" | "he" | "ur") {
        "rtl"
    } else {
        "ltr"
    }
}

/// Locales come from the JSON files in `lang/` and from rows in the `translations` table.
/// Adding a language needs no code change: add `lang/<code>.json` and, optionally,
/// a `language_name` entry. Database locales work the same way through the translations table.
pub async fn available() -> laravel::Result<Vec<Locale>> {
    let file_locales = file_locales();
    let file_codes: std::collections::HashSet<String> = file_locales.keys().cloned().collect();
    let mut codes: BTreeMap<String, String> = file_locales;
    let rows = Translation::query().get().await?;

    let names: BTreeMap<String, String> = rows
        .iter()
        .filter(|row| row.key == "language_name")
        .map(|row| (row.locale.clone(), row.value.clone()))
        .collect();
    let directions: BTreeMap<String, String> = rows
        .iter()
        .filter(|row| row.key == "direction")
        .map(|row| (row.locale.clone(), row.value.clone()))
        .collect();
    let calendars: BTreeMap<String, String> = rows
        .iter()
        .filter(|row| row.key == "calendar")
        .map(|row| (row.locale.clone(), row.value.clone()))
        .collect();

    for row in &rows {
        codes
            .entry(row.locale.clone())
            .or_insert_with_key(|code| names.get(code).cloned().unwrap_or_else(|| code.clone()));
    }

    Ok(codes
        .into_iter()
        .map(|(code, name)| Locale {
            direction: directions
                .get(&code)
                .cloned()
                .filter(|value| value == "rtl" || value == "ltr")
                .unwrap_or_else(|| direction(&code).to_owned()),
            calendar: calendars
                .get(&code)
                .cloned()
                .filter(|value| value == "jalali" || value == "gregorian")
                .unwrap_or_else(|| "gregorian".to_owned()),
            code: code.clone(),
            name: names.get(&code).cloned().unwrap_or(name),
            file_backed: file_codes.contains(&code),
        })
        .collect())
}

fn file_locales() -> BTreeMap<String, String> {
    let directory = config().app.base_path.join("lang");
    let mut locales = BTreeMap::new();

    let Ok(entries) = std::fs::read_dir(Path::new(&directory)) else {
        return locales;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }

        let Some(code) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };

        let name = std::fs::read_to_string(&path)
            .ok()
            .and_then(|contents| serde_json::from_str::<serde_json::Value>(&contents).ok())
            .and_then(|value| {
                value
                    .get("language_name")
                    .and_then(|name| name.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| code.to_owned());

        locales.insert(code.to_owned(), name);
    }

    locales
}

/// Whether a locale is backed by a file in `lang/`. Such locales cannot be fully
/// deleted; only their database overrides can be removed.
pub fn is_file_backed(code: &str) -> bool {
    let directory = config().app.base_path.join("lang");
    directory.join(format!("{code}.json")).is_file()
}
