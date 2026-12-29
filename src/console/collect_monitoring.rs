use laravel::console::{Console, command};

use crate::support::monitoring;

/// Collect website resource metrics and SSL expiry metrics, and evaluate alerts.
#[command("monitoring:collect")]
async fn collect_monitoring(console: &mut Console) -> laravel::Result<()> {
    let websites = monitoring::collect_all_websites().await?;
    console.line(format!("Collected monitoring metrics for {websites} websites."));
    Ok(())
}
