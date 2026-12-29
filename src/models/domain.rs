use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;
use crate::support::{access, permissions};

#[model]
pub struct Domain {
    pub id: u64,
    pub website_id: u64,
    pub tenant_id: u64,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub ssl_enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct DomainPolicy;

#[policy]
impl DomainPolicy {
    pub async fn manage(user: &User, domain: &Domain) -> laravel::Result<bool> {
        Ok(access::has_permission(user, permissions::WEBSITES_MANAGE).await?
            && access::can_access_tenant(user, domain.tenant_id).await?)
    }
}

#[factory(Domain)]
pub struct DomainFactory;

impl DomainFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Domain> {
        let email = fake.unique().email();
        let local: String = email
            .chars()
            .take_while(|character| *character != '@')
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();

        create!(Domain {
            website_id: 0,
            tenant_id: 0,
            name: format!("{local}.example.com"),
            kind: "alias",
            status: "active",
            ssl_enabled: false,
        })
    }

    pub fn for_website(self, website_id: u64, tenant_id: u64) -> Self {
        self.state(move |domain, _| domain.website_id(website_id).tenant_id(tenant_id))
    }
}
