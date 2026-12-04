use laravel::queue::{Queueable, job};

use crate::actions::wa_failover;

#[derive(Default, Queueable)]
pub struct CheckWaDeviceHealthJob;

#[job(queue = "wa", name = "wa.check_device_health", timeout = 1.minutes())]
impl CheckWaDeviceHealthJob {
    pub async fn handle(self) -> laravel::Result<()> {
        wa_failover::check_wa_device_health().await?;

        Ok(())
    }
}
