use laravel::console::{Console, command};
use laravel::model::{create, update};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::http::handlers::databases::queue_database_job;
use crate::models::{Database, DatabaseBackup, DatabaseBackupSchedule, Website};

/// Run due database backup schedules.
#[command("databases:run-backup-schedules")]
async fn run_backup_schedules(console: &mut Console) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().into();
    let schedules = DatabaseBackupSchedule::query()
        .filter(DatabaseBackupSchedule::enabled.eq(true))
        .get()
        .await?;

    let mut queued = 0usize;
    for schedule in schedules {
        if let Some(next_run_at) = schedule.next_run_at {
            if next_run_at > now {
                continue;
            }
        }

        let database = Database::query()
            .filter(Database::id.eq(schedule.database_id))
            .first()
            .await?;
        let Some(database) = database else {
            continue;
        };

        let mut backup = create!(DatabaseBackup {
            database_id: database.id,
            node_id: None,
            file_path: "",
            size_bytes: None,
            status: "pending",
            started_at: Some(now),
            finished_at: None,
        })
        .await?;
        let file_path = format!(
            "/home/veehost/tenants/{}/backups/{}_{}.sql",
            database.tenant_id, database.name, backup.id
        );
        update!(backup { file_path: &file_path }).await?;

        let website = if let Some(website_id) = database.website_id {
            Website::query()
                .filter(Website::id.eq(website_id))
                .first()
                .await?
        } else {
            None
        };
        if let Some(website) = website.as_ref() {
            if website.node_id.is_some() {
                update!(backup { node_id: website.node_id }).await?;
                queue_database_job(
                    website,
                    "database.backup",
                    serde_json::json!({
                        "backup_id": backup.id,
                        "database_id": database.id,
                        "website_id": website.id,
                        "engine": database.engine.as_str(),
                        "name": database.name.as_str(),
                        "file_path": file_path.as_str(),
                    }),
                )
                .await?;
            }
        }

        let backups = DatabaseBackup::query()
            .filter(DatabaseBackup::database_id.eq(database.id))
            .order_by(DatabaseBackup::id.desc())
            .get()
            .await?;
        for old in backups.into_iter().skip(schedule.retention as usize) {
            let _ = old.delete().await;
        }

        let next_run_at = match schedule.frequency.as_str() {
            "weekly" => now.plus(7.days()),
            "monthly" => now.plus(30.days()),
            _ => now.plus(1.day()),
        };
        let mut schedule = schedule;
        update!(schedule {
            last_run_at: now,
            next_run_at: next_run_at
        })
        .await?;
        queued += 1;
    }

    console.line(format!("Queued {queued} scheduled database backups."));
    Ok(())
}
