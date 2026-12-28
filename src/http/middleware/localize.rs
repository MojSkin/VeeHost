use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;

use crate::models::User;

#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    lang::set_locale(resolve(&request).await);

    next.run(request).await
}

async fn resolve(request: &Request) -> String {
    let user: Option<User> = request.user().await.unwrap_or_default();

    if let Some(locale) = user.and_then(|user| user.locale) {
        return locale;
    }

    if let Some(locale) = request
        .session()
        .ok()
        .and_then(|session| session.get::<String>("locale"))
    {
        return locale;
    }

    request.preferred_locale()
}
