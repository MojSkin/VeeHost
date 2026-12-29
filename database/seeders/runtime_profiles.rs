use laravel::db::seeder;

#[seeder]
pub async fn runtime_profiles() -> laravel::Result<()> {
    crate::support::hosting::ensure_runtime_profiles().await
}
