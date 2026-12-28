use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Node {
    pub id: u64,
    pub name: String,
    pub hostname: Option<String>,
    pub ip_address: Option<String>,
    #[serde(skip)]
    pub token_hash: Option<String>,
    pub status: String,
    pub last_seen_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
