use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct NodeCredential {
    pub id: u64,
    pub node_id: u64,
    pub kind: String,
    pub name: Option<String>,
    #[serde(skip)]
    pub secret_hash: Option<String>,
    pub public_key: Option<String>,
    pub fingerprint: Option<String>,
    pub status: String,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
