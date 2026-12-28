use std::collections::BTreeMap;
use std::path::Path;

use laravel::config;

use crate::models::Translation;

pub async fn dictionary(locale: &str) -> laravel::Result<BTreeMap<String, String>> {
    let mut entries = file_entries("en");

    if locale != "en" {
        entries.extend(file_entries(locale));
    }

    let overrides = Translation::query()
        .filter(Translation::locale.eq(locale))
        .get()
        .await?;

    for row in overrides {
        entries.insert(row.key, row.value);
    }

    Ok(entries)
}

fn file_entries(locale: &str) -> BTreeMap<String, String> {
    let path = config().app.base_path.join("lang").join(format!("{locale}.json"));

    let Ok(contents) = std::fs::read_to_string(Path::new(&path)) else {
        return BTreeMap::new();
    };

    let Ok(value) = serde_json::from_str::<serde_json::Value>(&contents) else {
        return BTreeMap::new();
    };

    value
        .as_object()
        .map(|object| {
            object
                .iter()
                .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}
