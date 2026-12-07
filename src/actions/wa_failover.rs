use laravel::mail;
use laravel::model::update;
use laravel::time::Timestamp;

use crate::actions::wa::{self, EnqueueWaInput};
use crate::config::janjiyan::JanjiyanConfig;
use crate::mail::WaDisconnectAlertMail;
use crate::models::{PlatformSetting, WaMessageKind, WaSlot};
use crate::services::fonnte::{self, FonnteDeviceResult};
use crate::support::shop_rules::normalize_whatsapp;

#[derive(Clone, Debug)]
pub struct WaHealthCheckResult {
    pub slot: WaSlot,
    pub connected: bool,
    pub device_status: String,
    pub alerted_email: bool,
    pub alerted_wa: bool,
    pub error: Option<String>,
}

/// Checks active Fonnte device connectivity and fires a one-shot alert to super-admin on disconnect (PRD 4.4, T4.06).
pub async fn check_wa_device_health() -> laravel::Result<WaHealthCheckResult> {
    let now: Timestamp = laravel::now().into();
    let mut settings = PlatformSetting::singleton().await?;
    let slot = settings.active_wa_slot;
    let prev_checked = settings.wa_last_checked_at;
    let prev_status = settings.wa_device_status.clone();

    let res = fonnte::check_device(slot, None).await;
    let (connected, device_status, error_detail) = match res {
        FonnteDeviceResult::Ok {
            connected,
            device_status,
            ..
        } => (connected, device_status, None),
        FonnteDeviceResult::Err { error, .. } => (false, "error".to_owned(), Some(error)),
    };

    let truncated_status: String = device_status.chars().take(30).collect();
    update!(settings {
        wa_device_status: truncated_status.clone(),
        wa_last_checked_at: Some(now),
        updated_at: now,
    })
    .await?;

    if connected {
        return Ok(WaHealthCheckResult {
            slot,
            connected: true,
            device_status: truncated_status,
            alerted_email: false,
            alerted_wa: false,
            error: None,
        });
    }

    let slot_label = match slot {
        WaSlot::Primary => "primary",
        WaSlot::Backup => "backup",
    };
    let reason = error_detail.unwrap_or_else(|| format!("Perangkat WA ({slot_label}) berstatus {truncated_status}"));

    // One-shot alert only when transitioning from connected/unknown to disconnected, not on every tick.
    let was_down = prev_checked.is_some() && !fonnte::is_connected_status(&prev_status);
    if was_down {
        return Ok(WaHealthCheckResult {
            slot,
            connected: false,
            device_status: truncated_status,
            alerted_email: false,
            alerted_wa: false,
            error: Some(reason),
        });
    }

    let cfg = laravel::config();
    let janjiyan = cfg.section::<JanjiyanConfig>();
    let admin_email = janjiyan
        .super_admin_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let admin_phone = janjiyan.super_admin_wa_phone.as_deref().and_then(normalize_whatsapp);
    let backup_available = fonnte::resolve_fonnte_token(WaSlot::Backup, None).is_some();

    let mut alerted_email = false;
    if let Some(email) = admin_email {
        let checked_at = now.to_string();
        if let Err(err) = mail::to(email)
            .send(WaDisconnectAlertMail {
                slot: slot_label.to_owned(),
                reason: reason.clone(),
                checked_at,
            })
            .await
        {
            tracing::error!(%err, "Failed to send WA health alert email");
        } else {
            alerted_email = true;
        }
    }

    let mut alerted_wa = false;
    if let Some(phone) = admin_phone
        && (slot == WaSlot::Backup || backup_available)
    {
        wa::enqueue(EnqueueWaInput {
            shop_id: None,
            order_id: None,
            to_phone: phone,
            kind: WaMessageKind::SystemAlert,
            body: format!(
                "[Bebasuhan Alert] Perangkat WA Fonnte ({slot_label}) terputus ({reason}) pada {now}. Segera cek dashboard Fonnte atau alihkan ke nomor cadangan."
            ),
        })
        .await?;
        alerted_wa = true;
    }

    Ok(WaHealthCheckResult {
        slot,
        connected: false,
        device_status: truncated_status,
        alerted_email,
        alerted_wa,
        error: Some(reason),
    })
}

/// Switches active outbound & opt-in slot to the backup number (PRD R2, T4.06).
/// Records `wa_failover_at` so automated order notices only go to customers who re-opt-in after failover.
pub async fn switch_wa_to_backup(backup_wa_number: Option<&str>) -> laravel::Result<PlatformSetting> {
    let now: Timestamp = laravel::now().into();
    let mut settings = PlatformSetting::singleton().await?;
    let cfg = laravel::config();
    let janjiyan = cfg.section::<JanjiyanConfig>();

    let resolved_backup = match backup_wa_number {
        Some(raw) => normalize_whatsapp(raw),
        None => settings
            .backup_wa_number
            .as_deref()
            .and_then(normalize_whatsapp)
            .or_else(|| janjiyan.wa_number_backup.as_deref().and_then(normalize_whatsapp)),
    };

    update!(settings {
        active_wa_slot: WaSlot::Backup,
        wa_device_status: "unknown",
        wa_last_checked_at: None::<Timestamp>,
        wa_failover_at: Some(now),
        backup_wa_number: resolved_backup,
        updated_at: now,
    })
    .await?;

    Ok(settings)
}

pub async fn switch_wa_to_primary(primary_wa_number: Option<&str>) -> laravel::Result<PlatformSetting> {
    let now: Timestamp = laravel::now().into();
    let mut settings = PlatformSetting::singleton().await?;
    let cfg = laravel::config();
    let janjiyan = cfg.section::<JanjiyanConfig>();

    let resolved_primary = match primary_wa_number {
        Some(raw) => normalize_whatsapp(raw),
        None => settings
            .primary_wa_number
            .as_deref()
            .and_then(normalize_whatsapp)
            .or_else(|| janjiyan.wa_number.as_deref().and_then(normalize_whatsapp)),
    };

    update!(settings {
        active_wa_slot: WaSlot::Primary,
        wa_failover_at: None::<Timestamp>,
        wa_device_status: "unknown",
        wa_last_checked_at: None::<Timestamp>,
        primary_wa_number: resolved_primary,
        updated_at: now,
    })
    .await?;

    Ok(settings)
}
