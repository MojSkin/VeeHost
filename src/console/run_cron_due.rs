use laravel::console::{Console, command};
use laravel::time::Timestamp;

use crate::support::cron;

/// Queue node jobs for enabled website cron jobs that are due.
#[command("cron:run-due")]
async fn run_cron_due(console: &mut Console) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    let queued = cron::queue_due_jobs(now).await?;
    console.line(format!("Queued {queued} due cron jobs."));
    Ok(())
}
