use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::support::locales;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateLocale {
    #[validate(required, max_length(16))]
    locale: String,
}

pub async fn update(auth: Auth<User>, session: Session, Valid(form): Valid<UpdateLocale>) -> laravel::Result<Redirect> {
    let available = locales::available().await?;

    if !available.iter().any(|locale| locale.code == form.locale) {
        invalid!(locale => "This language is not available.");
    }

    session.put("locale", &form.locale);

    if let Some(mut user) = auth.user().await? {
        update!(user {
            locale: Some(form.locale.clone())
        })
        .await?;
    }

    Ok(Redirect::back())
}
