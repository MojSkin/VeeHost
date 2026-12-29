use laravel::auth::policy;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{
    Database, Domain, SslCertificate, User, WebsiteDeployment, WebsiteEnvironment, WebsiteEnvironmentVariable,
    WebsiteHealthCheck, WebsiteLog, WebsiteRelease, WebsiteRuntimeSetting,
};
use crate::support::{access, permissions};

#[model]
pub struct Website {
    pub id: u64,
    pub tenant_id: u64,
    pub owner_id: Option<u64>,
    pub node_id: Option<u64>,
    pub runtime_profile_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub primary_domain: Option<String>,
    pub website_type: String,
    pub document_root: String,
    pub status: String,
    pub php_version: Option<String>,
    pub upstream_port: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub domains: HasMany<Domain>,
    #[has_many]
    pub environments: HasMany<WebsiteEnvironment>,
    #[has_many]
    pub runtime_settings: HasMany<WebsiteRuntimeSetting>,
    #[has_many]
    pub environment_variables: HasMany<WebsiteEnvironmentVariable>,
    #[has_many]
    pub releases: HasMany<WebsiteRelease>,
    #[has_many]
    pub deployments: HasMany<WebsiteDeployment>,
    #[has_many]
    pub health_checks: HasMany<WebsiteHealthCheck>,
    #[has_many]
    pub logs: HasMany<WebsiteLog>,
    #[has_many]
    pub ssl_certificates: HasMany<SslCertificate>,
    #[has_many]
    pub databases: HasMany<Database>,
}

pub struct WebsitePolicy;

#[policy]
impl WebsitePolicy {
    pub async fn view(user: &User, website: &Website) -> laravel::Result<bool> {
        Ok(access::has_permission(user, permissions::WEBSITES_VIEW).await?
            && access::can_access_tenant(user, website.tenant_id).await?)
    }

    pub async fn manage(user: &User, website: &Website) -> laravel::Result<bool> {
        Ok(access::has_permission(user, permissions::WEBSITES_MANAGE).await?
            && access::can_access_tenant(user, website.tenant_id).await?)
    }
}

#[factory(Website)]
pub struct WebsiteFactory;

impl WebsiteFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Website> {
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

        create!(Website {
            tenant_id: 0,
            name: fake.name(),
            slug: format!("site-{local}"),
            primary_domain: None,
            website_type: "static",
            document_root: "public",
            status: "pending",
            php_version: None,
            upstream_port: None,
        })
    }

    pub fn tenant(self, tenant_id: u64) -> Self {
        self.state(move |website, _| website.tenant_id(tenant_id))
    }
}
