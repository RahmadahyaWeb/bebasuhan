mod inspire;
mod seed_soklenn;

use laravel::schedule::{self, Schedule};

use crate::jobs::{CheckWaDeviceHealthJob, ProcessWaQueueJob};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .job(ProcessWaQueueJob::default())
        .name("wa-queue")
        .every_minute()
        .without_overlapping();
    schedule
        .job(CheckWaDeviceHealthJob)
        .name("wa-health")
        .every_five_minutes()
        .without_overlapping();
}
