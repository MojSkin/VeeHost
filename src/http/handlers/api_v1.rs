use laravel::prelude::*;
use serde_json::json;

use crate::models::{ApiToken, User, Website};
use crate::support::{access, api_tokens as token_support, billing, hosting};

fn bearer_token(request: &Request) -> Option<String> {
    let value = request.headers().get("authorization")?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_owned())
    }
}

async fn authenticate_request(request: &Request) -> laravel::Result<(ApiToken, User)> {
    let Some(raw) = bearer_token(request) else {
        return Err(laravel::abort_with(401, "A bearer API token is required."));
    };
    let Some((token, user)) = token_support::authenticate(&raw).await? else {
        return Err(laravel::abort_with(401, "The API token is invalid or revoked."));
    };
    Ok((token, user))
}

async fn authorize(request: &Request, scope: &str) -> laravel::Result<(ApiToken, User)> {
    let (token, user) = authenticate_request(request).await?;
    if !token_support::has_scope(&token, scope) {
        return Err(laravel::abort_with(403, "This API token does not have the required scope."));
    }
    Ok((token, user))
}

pub async fn me(request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let (token, user) = authenticate_request(&request).await?;
    Ok(Json(json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "scopes": token_support::parse_scopes(&token.scopes),
    })))
}

pub async fn websites(request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let (_, user) = authorize(&request, "websites.read").await?;
    let websites = Website::query().order_by(Website::id.asc()).get().await?;
    let mut rows = Vec::new();
    for website in websites {
        if !access::can_access_tenant(&user, website.tenant_id).await? {
            continue;
        }
        rows.push(json!({
            "id": website.id,
            "name": website.name,
            "slug": website.slug,
            "website_type": website.website_type,
            "document_root": website.document_root,
            "status": website.status,
        }));
    }
    Ok(Json(json!({ "websites": rows })))
}

pub async fn billing(request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let (_, user) = authorize(&request, "billing.read").await?;
    let tenant = hosting::personal_tenant(&user).await?;
    let active = billing::active_subscription(tenant.id).await?;
    let usage = billing::usage_counts(tenant.id).await?;
    let plan = active.as_ref().map(|(subscription, plan)| {
        json!({
            "id": plan.id,
            "name": plan.name,
            "price_cents": subscription.price_cents,
            "currency": subscription.currency,
            "billing_cycle": plan.billing_cycle,
        })
    });
    Ok(Json(json!({
        "tenant_id": tenant.id,
        "plan": plan,
        "usage": {
            "websites": usage.websites,
            "databases": usage.databases,
            "processes": usage.processes,
            "cron_jobs": usage.cron_jobs,
        }
    })))
}
