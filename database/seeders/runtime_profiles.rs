use laravel::db::seeder;
use laravel::model::create;

use crate::models::RuntimeProfile;

const PROFILES: &[(&str, &str, Option<&str>, &str)] = &[
    ("No runtime", "none", None, "static"),
    ("PHP-FPM 8.1", "php-fpm", Some("8.1"), "php,laravel"),
    ("PHP-FPM 8.2", "php-fpm", Some("8.2"), "php,laravel"),
    ("PHP-FPM 8.3", "php-fpm", Some("8.3"), "php,laravel"),
    ("Node.js 22", "node", Some("22"), "process-app"),
    ("Docker 27", "docker", Some("27"), "docker-app"),
];

#[seeder]
pub async fn runtime_profiles() -> laravel::Result<()> {
    for (name, kind, version, capabilities) in PROFILES {
        let existing = match version {
            Some(version) => {
                RuntimeProfile::query()
                    .filter(RuntimeProfile::kind.eq(*kind) & RuntimeProfile::version.eq(*version))
                    .first()
                    .await?
            }
            None => {
                RuntimeProfile::query()
                    .filter(RuntimeProfile::kind.eq(*kind))
                    .first()
                    .await?
            }
        };

        if existing.is_none() {
            create!(RuntimeProfile {
                name: *name,
                kind: *kind,
                version: *version,
                status: "active",
                supported: true,
                capabilities: Some((*capabilities).to_owned()),
            })
            .await?;
        }
    }

    Ok(())
}
