use laravel::model::update;
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{CronJob, NodeJob, Website};
use crate::support::hosting;

/// Basic five-field cron schedule validation (minute hour day-of-month month day-of-week).
pub fn valid_schedule(schedule: &str) -> bool {
    let fields: Vec<&str> = schedule.split_whitespace().collect();
    if fields.len() != 5 {
        return false;
    }

    fields.iter().all(|field| {
        !field.is_empty()
            && field.len() <= 20
            && field
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '*' | '/' | ',' | '-' | '?'))
    })
}

/// A cron command must be one line and must not contain control characters.
pub fn valid_command(command: &str) -> bool {
    let trimmed = command.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 500
        && !trimmed
            .chars()
            .any(|character| character.is_control() || character == '\0')
}

/// Push the enabled cron jobs of a website to its node.
pub async fn sync_cron_jobs(website: &Website) -> laravel::Result<()> {
    if website.node_id.is_none() {
        return Ok(());
    }

    let jobs = CronJob::query()
        .filter(CronJob::website_id.eq(website.id) & CronJob::enabled.eq(true))
        .order_by(CronJob::id.asc())
        .get()
        .await?;

    let entries: Vec<serde_json::Value> = jobs
        .iter()
        .map(|job| {
            json!({
                "schedule": job.schedule,
                "command": job.command,
            })
        })
        .collect();

    hosting::queue_job(
        website,
        "cron.apply",
        json!({
            "website_id": website.id,
            "slug": website.slug,
            "user": "www-data",
            "entries": entries,
        }),
    )
    .await?;

    Ok(())
}

fn payload_u64(payload: Option<&str>, key: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(payload?).ok()?;
    value.get(key)?.as_u64()
}

fn is_wildcard(field: &str) -> bool {
    matches!(field.trim(), "*" | "?")
}

fn field_matches(field: &str, value: u32, min: u32, max: u32) -> Option<bool> {
    let mut matched = false;

    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }

        let (base, step) = match part.split_once('/') {
            Some((base, step)) => {
                let step: u32 = step.parse().ok()?;
                if step == 0 {
                    return None;
                }
                (base, step)
            }
            None => (part, 1),
        };

        let (start, end) = if matches!(base, "*" | "?") {
            (min, max)
        } else if let Some((start, end)) = base.split_once('-') {
            let start: u32 = start.parse().ok()?;
            let end: u32 = end.parse().ok()?;
            if start > end || start < min || end > max {
                return None;
            }
            (start, end)
        } else {
            let single: u32 = base.parse().ok()?;
            if single < min || single > max {
                return None;
            }
            if part.contains('/') {
                (single, max)
            } else {
                (single, single)
            }
        };

        if value >= start && value <= end && (value - start) % step == 0 {
            matched = true;
        }
    }

    Some(matched)
}

/// UTC calendar fields from a Unix timestamp: year, month, day, hour, minute, weekday (0 = Sunday).
fn utc_fields(unix_seconds: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = unix_seconds.div_euclid(86_400);
    let seconds = unix_seconds.rem_euclid(86_400);
    let hour = (seconds / 3_600) as u32;
    let minute = ((seconds % 3_600) / 60) as u32;
    let weekday = (days + 4).rem_euclid(7) as u32;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = (yoe + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if month <= 2 {
        year += 1;
    }

    (year, month, day, hour, minute, weekday)
}

/// True when the five-field cron schedule matches the given UTC minute.
pub fn schedule_matches_at(schedule: &str, unix_seconds: i64) -> bool {
    let fields: Vec<&str> = schedule.split_whitespace().collect();
    if fields.len() != 5 {
        return false;
    }

    let (_, month, day, hour, minute, weekday) = utc_fields(unix_seconds);

    let minute_ok = field_matches(fields[0], minute, 0, 59);
    let hour_ok = field_matches(fields[1], hour, 0, 23);
    let dom_ok = field_matches(fields[2], day, 1, 31);
    let month_ok = field_matches(fields[3], month, 1, 12);
    let dow_ok = field_matches(fields[4], weekday, 0, 6).or_else(|| {
        if weekday == 0 {
            field_matches(fields[4], 7, 0, 7)
        } else {
            Some(false)
        }
    });

    let (Some(minute_ok), Some(hour_ok), Some(dom_ok), Some(month_ok), Some(dow_ok)) =
        (minute_ok, hour_ok, dom_ok, month_ok, dow_ok)
    else {
        return false;
    };

    let day_ok = if !is_wildcard(fields[2]) && !is_wildcard(fields[4]) {
        dom_ok || dow_ok
    } else {
        dom_ok && dow_ok
    };

    minute_ok && hour_ok && day_ok && month_ok
}

/// True when the five-field cron schedule matches the timestamp's UTC minute.
pub fn schedule_matches(schedule: &str, at: Timestamp) -> bool {
    schedule_matches_at(schedule, at.as_second())
}

async fn active_run_exists(node_id: u64, cron_job_id: u64) -> laravel::Result<bool> {
    let jobs = NodeJob::query()
        .filter(
            NodeJob::node_id.eq(node_id)
                & NodeJob::kind.eq("cron.run")
                & NodeJob::status.eq("pending"),
        )
        .get()
        .await?;
    let running = NodeJob::query()
        .filter(
            NodeJob::node_id.eq(node_id)
                & NodeJob::kind.eq("cron.run")
                & NodeJob::status.eq("running"),
        )
        .get()
        .await?;

    Ok(jobs
        .into_iter()
        .chain(running)
        .any(|job| payload_u64(job.payload.as_deref(), "cron_job_id") == Some(cron_job_id)))
}

/// Queue `cron.run` node jobs for enabled cron jobs due in the current UTC minute.
pub async fn queue_due_jobs(at: Timestamp) -> laravel::Result<usize> {
    let jobs = CronJob::query()
        .filter(CronJob::enabled.eq(true))
        .order_by(CronJob::id.asc())
        .get()
        .await?;

    let mut queued = 0;
    for job in jobs {
        if !schedule_matches(&job.schedule, at) {
            continue;
        }
        if let Some(last_run_at) = job.last_run_at
            && last_run_at.as_second().div_euclid(60) >= at.as_second().div_euclid(60)
        {
            continue;
        }

        let Some(website) = Website::query()
            .filter(Website::id.eq(job.website_id))
            .first()
            .await?
        else {
            continue;
        };
        let Some(node_id) = website.node_id else {
            continue;
        };
        if active_run_exists(node_id, job.id).await? {
            continue;
        }

        hosting::queue_job(
            &website,
            "cron.run",
            json!({
                "cron_job_id": job.id,
                "website_id": website.id,
                "slug": website.slug,
                "user": "www-data",
                "command": job.command,
            }),
        )
        .await?;
        queued += 1;
    }

    Ok(queued)
}

/// Apply a `cron.run` node job result to the cron job's last run fields.
pub async fn apply_job_result(
    kind: &str,
    payload: Option<&str>,
    succeeded: bool,
    retry: bool,
) -> laravel::Result<()> {
    if kind != "cron.run" {
        return Ok(());
    }
    if !succeeded && retry {
        return Ok(());
    }

    let Some(cron_job_id) = payload_u64(payload, "cron_job_id") else {
        return Ok(());
    };
    let Some(mut job) = CronJob::query()
        .filter(CronJob::id.eq(cron_job_id))
        .first()
        .await?
    else {
        return Ok(());
    };

    let now: Timestamp = laravel::now().into();
    let status = if succeeded { "completed" } else { "failed" };
    update!(job {
        last_run_at: Some(now),
        last_status: Some(status.to_owned()),
    })
    .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cron_schedules_match_utc_minutes() {
        // 2024-01-01 00:00:00 UTC, Monday.
        let monday_midnight = 1_704_067_200_i64;
        assert!(schedule_matches_at("0 0 1 1 *", monday_midnight));
        assert!(schedule_matches_at("0 0 * * 1", monday_midnight));
        assert!(schedule_matches_at("*/15 * * * *", monday_midnight));
        assert!(!schedule_matches_at("1 * * * *", monday_midnight));
        assert!(!schedule_matches_at("0 0 1 1 *", monday_midnight + 60));
        assert!(!schedule_matches_at("not a cron", monday_midnight));
    }

    #[test]
    fn schedule_validation_stays_limited_to_five_fields() {
        assert!(valid_schedule("*/5 * * * *"));
        assert!(valid_schedule("0 3 1,15 * 1-5"));
        assert!(!valid_schedule("* * *"));
        assert!(!valid_schedule("* * * * * *"));
    }
}
