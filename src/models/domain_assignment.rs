use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct DomainAssignment {
    pub id: u64,
    pub domain_id: u64,
    pub website_id: u64,
    pub role: String,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
