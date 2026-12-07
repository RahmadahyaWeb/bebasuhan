use std::time::Duration;

use laravel::db;
use laravel::model::{create, update};
use laravel::str;
use laravel::time::{Timestamp, ToSpan};

use crate::models::{PlatformSetting, WaMessage, WaMessageKind, WaMessageStatus, WaOptin, WaOptinStatus, WaSlot};
use crate::services::fonnte::{self, FonnteSendInput, FonnteSendResult};
use crate::support::shop_rules::normalize_whatsapp;

pub const DEFAULT_MAX_BATCH: usize = 4;
pub const MAX_WA_ATTEMPTS: i32 = 3;
pub const MIN_DELAY_MS: u64 = 5_000;
pub const MAX_DELAY_MS: u64 = 15_000;

const RETRY_BACKOFF_SECS: [i64; 2] = [120, 300];

#[derive(Debug, thiserror::Error)]
#[error("Jenis pesan WA \"{0}\" dilarang lewat nomor Bebasuhan. Promo dan kampanye harus lewat WA toko.")]
pub struct DisallowedWaKindError(pub String);

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct EnqueueWaError(pub String);

pub struct EnqueueWaInput {
    pub shop_id: Option<u64>,
    pub order_id: Option<u64>,
    pub to_phone: String,
    pub body: String,
    pub kind: WaMessageKind,
}

#[derive(Clone, Debug)]
pub struct WaQueueOptions {
    pub max_batch: usize,
    pub hourly_limit: Option<i32>,
    pub daily_limit: Option<i32>,
    pub slot: Option<WaSlot>,
    pub wa_failover_at: Option<Option<Timestamp>>,
    pub skip_sleep: bool,
}

impl Default for WaQueueOptions {
    fn default() -> Self {
        Self {
            max_batch: DEFAULT_MAX_BATCH,
            hourly_limit: None,
            daily_limit: None,
            slot: None,
            wa_failover_at: None,
            skip_sleep: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaQueueResult {
    pub processed: usize,
    pub sent: usize,
    pub retried: usize,
    pub failed: usize,
    pub skipped_limit: bool,
    pub delays_ms: Vec<u64>,
}

enum ClaimResult {
    Empty,
    LimitReached,
    Claimed(Box<WaMessage>),
}

/// Hard code-level block rejecting `promo` and any non-transactional kind on Bebasuhan's platform number.
pub fn validate_wa_kind(raw_kind: &str) -> Result<WaMessageKind, DisallowedWaKindError> {
    WaMessageKind::parse_allowed(raw_kind).ok_or_else(|| DisallowedWaKindError(raw_kind.to_owned()))
}

pub async fn enqueue_raw_kind(
    raw_kind: &str,
    shop_id: Option<u64>,
    order_id: Option<u64>,
    to_phone: &str,
    body: &str,
) -> laravel::Result<WaMessage> {
    let kind = validate_wa_kind(raw_kind)
        .map_err(|err| laravel::Error::new(laravel::http::StatusCode::UNPROCESSABLE_ENTITY, err))?;
    enqueue(EnqueueWaInput {
        shop_id,
        order_id,
        to_phone: to_phone.to_owned(),
        body: body.to_owned(),
        kind,
    })
    .await
}

pub async fn enqueue(input: EnqueueWaInput) -> laravel::Result<WaMessage> {
    if !matches!(input.kind, WaMessageKind::SystemAlert | WaMessageKind::BotReply) && input.shop_id.is_none() {
        return Err(laravel::Error::new(
            laravel::http::StatusCode::UNPROCESSABLE_ENTITY,
            EnqueueWaError(format!(
                "shop_id wajib diisi untuk pesan WA jenis \"{}\"",
                input.kind.as_str()
            )),
        ));
    }

    let Some(normalized_phone) = normalize_whatsapp(&input.to_phone) else {
        return Err(laravel::Error::new(
            laravel::http::StatusCode::UNPROCESSABLE_ENTITY,
            EnqueueWaError("Nomor WA tujuan tidak valid".to_owned()),
        ));
    };

    let body = input.body.trim().to_owned();
    if body.is_empty() {
        return Err(laravel::Error::new(
            laravel::http::StatusCode::UNPROCESSABLE_ENTITY,
            EnqueueWaError("Isi pesan WA tidak boleh kosong".to_owned()),
        ));
    }

    create!(WaMessage {
        shop_id: input.shop_id,
        order_id: input.order_id,
        to_phone: normalized_phone,
        body,
        kind: input.kind,
        status: WaMessageStatus::Queued,
        attempts: 0,
        created_at: laravel::now(),
    })
    .await
}

pub fn pick_random_delay_ms() -> u64 {
    let span = MAX_DELAY_MS - MIN_DELAY_MS + 1;
    let bytes = str::uuid().into_bytes();
    let sample = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[7], bytes[9],
    ]);
    MIN_DELAY_MS + (sample % span)
}

pub async fn is_customer_opted_in(
    shop_id: u64,
    raw_phone: &str,
    min_updated_at: Option<Timestamp>,
) -> laravel::Result<bool> {
    let Some(phone) = normalize_whatsapp(raw_phone) else {
        return Ok(false);
    };

    let mut query = WaOptin::query()
        .filter(WaOptin::shop_id.eq(shop_id) & WaOptin::phone.eq(&phone) & WaOptin::status.eq(WaOptinStatus::Aktif));
    if let Some(min_ts) = min_updated_at {
        query = query.filter(WaOptin::updated_at.ge(min_ts));
    }

    query.exists().await
}

async fn claim_next_message(now: Timestamp, hourly_limit: i32, daily_limit: i32) -> laravel::Result<ClaimResult> {
    let one_hour_ago = now - 1.hours();
    let one_day_ago = now - 24.hours();

    db::transaction(async |_| {
        let Some(mut next) = WaMessage::query()
            .filter(
                WaMessage::status.eq(WaMessageStatus::Queued)
                    & (WaMessage::next_retry_at.is_null() | WaMessage::next_retry_at.le(now)),
            )
            .order_by(WaMessage::created_at.asc())
            .order_by(WaMessage::id.asc())
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(ClaimResult::Empty);
        };

        let hour_count = WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Sent) & WaMessage::sent_at.ge(one_hour_ago))
            .count()
            .await? as i32;

        if hour_count >= hourly_limit {
            return Ok(ClaimResult::LimitReached);
        }

        let day_count = WaMessage::query()
            .filter(WaMessage::status.eq(WaMessageStatus::Sent) & WaMessage::sent_at.ge(one_day_ago))
            .count()
            .await? as i32;

        if day_count >= daily_limit {
            return Ok(ClaimResult::LimitReached);
        }

        update!(next {
            status: WaMessageStatus::Sending,
        })
        .await?;

        Ok(ClaimResult::Claimed(Box::new(next)))
    })
    .await
}

/// Drains queued WA messages with row locks, hourly/daily rate caps, 5-15s pacing, and 3-attempt backoff retry (PRD 4.3 #5).
pub async fn process_wa_queue(options: WaQueueOptions) -> laravel::Result<WaQueueResult> {
    let settings = PlatformSetting::singleton().await?;
    let max_batch = options.max_batch;
    let hourly_limit = options.hourly_limit.unwrap_or(settings.hourly_limit).max(0);
    let daily_limit = options.daily_limit.unwrap_or(settings.daily_limit).max(0);
    let slot = options.slot.unwrap_or(settings.active_wa_slot);
    let failover_at = match options.wa_failover_at {
        Some(override_ts) => override_ts,
        None => (slot == WaSlot::Backup).then_some(settings.wa_failover_at).flatten(),
    };

    let mut result = WaQueueResult::default();

    for _ in 0..max_batch {
        let now: Timestamp = laravel::now().into();
        let claim = claim_next_message(now, hourly_limit, daily_limit).await?;
        let mut row = match claim {
            ClaimResult::Empty => break,
            ClaimResult::LimitReached => {
                result.skipped_limit = true;
                break;
            }
            ClaimResult::Claimed(row) => *row,
        };

        if result.processed > 0 {
            let delay_ms = pick_random_delay_ms();
            result.delays_ms.push(delay_ms);
            if !options.skip_sleep {
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            }
        }

        result.processed += 1;

        // PRD R2: in backup failover mode, automated customer order notices only go to customers who re-opted-in after failover.
        if slot == WaSlot::Backup
            && row.kind == WaMessageKind::OrderNotice
            && let Some(cutoff) = failover_at
        {
            let allowed = match row.shop_id {
                Some(shop_id) => is_customer_opted_in(shop_id, &row.to_phone, Some(cutoff)).await?,
                None => false,
            };
            if !allowed {
                let next_attempts = row.attempts + 1;
                update!(row {
                    status: WaMessageStatus::Failed,
                    attempts: next_attempts,
                    last_error: Some(
                        "Blocked by backup failover rule: customer has not re-opted-in since failover".to_owned()
                    ),
                    next_retry_at: None::<Timestamp>,
                })
                .await?;
                result.failed += 1;
                continue;
            }
        }

        let send_input = FonnteSendInput::new(row.to_phone.clone(), row.body.clone(), slot);
        let sent_res = fonnte::send_message(&send_input).await;
        let finished_at: Timestamp = laravel::now().into();
        let next_attempts = row.attempts + 1;

        match sent_res {
            FonnteSendResult::Ok { provider_id, .. } => {
                update!(row {
                    status: WaMessageStatus::Sent,
                    attempts: next_attempts,
                    sent_at: Some(finished_at),
                    provider_id,
                    last_error: None::<String>,
                    next_retry_at: None::<Timestamp>,
                })
                .await?;
                result.sent += 1;
            }
            FonnteSendResult::Err { error, retryable, .. } => {
                let err_msg: String = error.chars().take(1000).collect();
                if next_attempts >= MAX_WA_ATTEMPTS || !retryable {
                    update!(row {
                        status: WaMessageStatus::Failed,
                        attempts: next_attempts,
                        last_error: Some(err_msg),
                        next_retry_at: None::<Timestamp>,
                    })
                    .await?;
                    result.failed += 1;
                } else {
                    let backoff_idx = usize::try_from(next_attempts - 1)
                        .unwrap_or(0)
                        .min(RETRY_BACKOFF_SECS.len() - 1);
                    let next_retry = finished_at + RETRY_BACKOFF_SECS[backoff_idx].seconds();
                    update!(row {
                        status: WaMessageStatus::Queued,
                        attempts: next_attempts,
                        last_error: Some(err_msg),
                        next_retry_at: Some(next_retry),
                    })
                    .await?;
                    result.retried += 1;
                }
            }
        }
    }

    Ok(result)
}
