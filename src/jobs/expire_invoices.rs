use laravel::queue::{Queueable, job};

use crate::actions::billing;

#[derive(Default, Queueable)]
pub struct ExpireInvoicesJob;

#[job(name = "billing.expire_invoices", timeout = 1.minutes())]
impl ExpireInvoicesJob {
    pub async fn handle(self) -> laravel::Result<()> {
        billing::expire_invoices().await?;

        Ok(())
    }
}
