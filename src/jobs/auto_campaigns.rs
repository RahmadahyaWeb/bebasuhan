use laravel::queue::{Queueable, job};

use crate::actions::campaigns;

#[derive(Default, Queueable)]
pub struct AutoCampaignsJob;

#[job(queue = "wa", name = "campaigns.auto", timeout = 5.minutes())]
impl AutoCampaignsJob {
    pub async fn handle(self) -> laravel::Result<()> {
        campaigns::run_auto_campaigns().await?;

        Ok(())
    }
}
