use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, dashboard, locale, translations, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.post("/locale", locale::update);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login).middleware(Throttle::per_minute(20));
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(20));
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.post("/logout", auth::logout);

        route.get("/admin", admin::dashboard);

        route.get("/admin/translations", translations::index);
        route.post("/admin/translations", translations::store);
        route.post("/admin/translations/remove", translations::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
