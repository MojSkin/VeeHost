mod agent_key;
mod collect_monitoring;
mod create_admin;
mod inspire;
mod node_credentials;
mod record_usage;
mod register_node;
mod run_backup_schedules;
mod run_cron_due;
mod run_ssl_renewals;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("databases:run-backup-schedules").hourly();
    schedule.command("monitoring:collect").hourly();
    schedule.command("ssl:renew-due").hourly();
    schedule.command("cron:run-due").every_minute();
    schedule.command("billing:record-usage").hourly();
}
