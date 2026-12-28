use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;
use crate::support::translations;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let locale = laravel::lang::locale();
        let dictionary = translations::dictionary(&locale).await?;

        Ok(props! {
            name => laravel::config().app.name.clone(),
            locale => &locale,
            direction => direction(&locale),
            translations => dictionary,
            auth => json!({ "user": user }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

fn direction(locale: &str) -> &'static str {
    let language = locale.split(['-', '_']).next().unwrap_or(locale);

    if matches!(language, "ar" | "fa" | "he" | "ur") {
        "rtl"
    } else {
        "ltr"
    }
}
