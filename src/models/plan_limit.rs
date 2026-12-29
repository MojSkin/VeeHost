use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct PlanLimit {
    pub id: u64,
    pub plan_id: u64,
    pub resource: String,
    pub limit_value: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
