use laravel::queue::{Queueable, job};

use crate::actions::pickup_reminders;

#[derive(Default, Queueable)]
pub struct PickupRemindersJob;

#[job(queue = "wa", name = "orders.pickup_reminders", timeout = 2.minutes())]
impl PickupRemindersJob {
    pub async fn handle(self) -> laravel::Result<()> {
        pickup_reminders::process_pickup_reminders().await?;

        Ok(())
    }
}
