use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;
use crate::support::{access, locales, translations};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let permissions = match &user {
            Some(user) => access::permissions_for(user).await?,
            None => Vec::new(),
        };
        let locale = laravel::lang::locale();
        let dictionary = translations::dictionary(&locale).await?;
        let available = locales::available().await?;

        Ok(props! {
            name => laravel::config().app.name.clone(),
            locale => &locale,
            direction => locales::direction(&locale),
            locales => available,
            translations => dictionary,
            auth => json!({ "user": user, "permissions": permissions }),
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
