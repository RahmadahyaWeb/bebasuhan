use laravel::queue::{Queueable, job};

use crate::actions::plan_expiry;

#[derive(Default, Queueable)]
pub struct ExpireProJob;

#[job(name = "billing.expire_pro", timeout = 2.minutes())]
impl ExpireProJob {
    pub async fn handle(self) -> laravel::Result<()> {
        plan_expiry::run_plan_expiry().await?;

        Ok(())
    }
}
