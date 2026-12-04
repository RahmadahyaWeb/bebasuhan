use laravel::queue::{Queueable, job};

use crate::actions::wa::{self, DEFAULT_MAX_BATCH, WaQueueOptions};

#[derive(Queueable)]
pub struct ProcessWaQueueJob {
    #[serde(default)]
    pub max_batch: Option<usize>,
    #[serde(default)]
    pub skip_sleep: bool,
}

impl Default for ProcessWaQueueJob {
    fn default() -> Self {
        Self {
            max_batch: Some(DEFAULT_MAX_BATCH),
            skip_sleep: false,
        }
    }
}

#[job(queue = "wa", name = "wa.process_queue", timeout = 2.minutes())]
impl ProcessWaQueueJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let options = WaQueueOptions {
            max_batch: self.max_batch.unwrap_or(DEFAULT_MAX_BATCH),
            skip_sleep: self.skip_sleep,
            ..Default::default()
        };

        wa::process_wa_queue(options).await?;

        Ok(())
    }
}

/// Guarded single-message enqueue job verifying that `promo` kinds are rejected at the code boundary.
#[derive(Queueable)]
pub struct EnqueueWaMessageJob {
    pub kind: String,
    pub shop_id: Option<u64>,
    pub order_id: Option<u64>,
    pub to_phone: String,
    pub body: String,
}

#[job(queue = "wa", name = "wa.enqueue_message", tries = 1)]
impl EnqueueWaMessageJob {
    pub async fn handle(self) -> laravel::Result<()> {
        wa::enqueue_raw_kind(&self.kind, self.shop_id, self.order_id, &self.to_phone, &self.body).await?;

        Ok(())
    }
}
