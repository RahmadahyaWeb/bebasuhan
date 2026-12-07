mod inspire;
mod seed_soklenn;

use laravel::schedule::{self, Schedule};

use crate::jobs::{
    AutoCampaignsJob, CheckWaDeviceHealthJob, ExpireInvoicesJob, ExpireProJob, PickupRemindersJob, ProcessWaQueueJob,
};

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
    schedule
        .job(PickupRemindersJob)
        .name("pickup-reminders")
        .every_minute()
        .without_overlapping();
    // Daily rules per shop timezone; hourly runs are idempotent (queue dedupe keys) and catch every zone's "today".
    schedule
        .job(AutoCampaignsJob)
        .name("auto-campaigns")
        .hourly()
        .without_overlapping();
    schedule
        .job(ExpireInvoicesJob)
        .name("expire-invoices")
        .every_five_minutes()
        .without_overlapping();
    // Hourly at :00 like the Next cron; every write is conditional, so reruns change nothing.
    schedule
        .job(ExpireProJob)
        .name("expire-pro")
        .hourly()
        .without_overlapping();
}
