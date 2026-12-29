use laravel::console::{Console, command};

use crate::support::ssl;

/// Queue renewals and deployment jobs for certificates that expire soon.
#[command("ssl:renew-due")]
async fn run_ssl_renewals(console: &mut Console) -> laravel::Result<()> {
    let queued = ssl::automate_renewals().await?;
    console.line(format!("Queued {queued} SSL renewals."));
    Ok(())
}
