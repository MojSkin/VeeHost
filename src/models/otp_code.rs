use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct OtpCode {
    pub id: u64,
    pub phone: String,
    pub code: String,
    pub expires_at: Timestamp,
    pub used: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
