use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Domain, User, Website, WebsitePolicy};
use crate::support::{access, audit, hosting, permissions, web_server};

#[laravel::input]
#[validate(authenticated)]
pub struct SaveDomain {
    #[transform(lowercase)]
    #[validate(required, max_length(253))]
    name: String,
    #[validate(one_of(["primary", "alias", "subdomain"]))]
    kind: Option<String>,
    #[serde(default)]
    ssl_enabled: bool,
}

pub async fn store(
    user: Authenticated<User>,
    Params(website_id): Params<u64>,
    Valid(form): Valid<SaveDomain>,
) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DOMAINS_MANAGE).await?;

    let Some(mut website) = Website::query().filter(Website::id.eq(website_id)).first().await? else {
        return Err(laravel::abort(404));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let name = form.name.trim().to_owned();
    if !web_server::valid_domain(&name) {
        invalid!(name => "The domain name is not valid.");
    }

    let exists = Domain::query().filter(Domain::name.eq(&name)).first().await?.is_some();
    if exists {
        invalid!(name => "This domain is already in use.");
    }

    let kind = form.kind.as_deref().unwrap_or("alias");

    create!(Domain {
        website_id: website.id,
        tenant_id: website.tenant_id,
        name: &name,
        kind,
        status: "active",
        ssl_enabled: form.ssl_enabled,
    })
    .await?;

    if kind == "primary" || website.primary_domain.is_none() {
        update!(website {
            primary_domain: Some(&name),
        })
        .await?;
    }

    hosting::sync_web_server(&mut website).await?;

    audit::record(
        Some(&user),
        "domains.created",
        &format!("Added domain '{}' to website '{}'", name, website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Domain {} was added.", name)))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    access::authorize(&user, permissions::DOMAINS_MANAGE).await?;

    let Some(domain) = Domain::query().filter(Domain::id.eq(id)).first().await? else {
        return Err(laravel::abort(404));
    };

    let Some(mut website) = Website::query()
        .filter(Website::id.eq(domain.website_id))
        .first()
        .await?
    else {
        domain.delete().await?;
        return Ok(Redirect::to("/websites").with("status", "Domain was removed."));
    };

    if !WebsitePolicy::manage(&user, &website).await? {
        return Err(laravel::abort(403));
    }

    let name = domain.name.clone();
    domain.delete().await?;

    if website.primary_domain.as_deref() == Some(name.as_str()) {
        let next = Domain::query()
            .filter(Domain::website_id.eq(website.id))
            .order_by(Domain::id.asc())
            .first()
            .await?;

        update!(website {
            primary_domain: next.map(|row| row.name),
        })
        .await?;
    }

    hosting::sync_web_server(&mut website).await?;

    audit::record(
        Some(&user),
        "domains.deleted",
        &format!("Removed domain '{}' from website '{}'", name, website.name),
    )
    .await?;

    Ok(Redirect::to("/websites").with("status", format!("Domain {} was removed.", name)))
}
