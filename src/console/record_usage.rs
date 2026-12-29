use laravel::console::{Console, command};

use crate::support::billing;

/// Store a usage snapshot for every tenant.
#[command("billing:record-usage")]
async fn record_usage(console: &mut Console) -> laravel::Result<()> {
    let tenants = billing::record_all_usage().await?;
    console.line(format!("Recorded usage for {tenants} tenants."));
    Ok(())
}
