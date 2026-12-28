mod agent_key;
mod create_admin;
mod inspire;
mod node_credentials;
mod register_node;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
