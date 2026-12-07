use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;
use serde_json::Value;

use crate::actions::admin::{self, ADMIN_TZ};
use crate::support::format::{format_datetime_tz, rupiah};

#[derive(Serialize)]
struct AuditRowView {
    id: u64,
    title: String,
    line: String,
}

fn action_label(action: &str) -> &str {
    match action {
        "admin.invoice_activate" => "Aktifkan tagihan",
        "admin.invoice_reject" => "Tolak tagihan",
        "admin.pro_manual" => "Ubah paket tanpa tagihan",
        "admin.shop_suspend" => "Tangguhkan toko",
        "admin.shop_unsuspend" => "Aktifkan toko lagi",
        "admin.standee_status" => "Ubah status standee",
        "admin.wa_switch" => "Pindah nomor WA Bebasuhan",
        "admin.wa_limits" => "Ubah batas kirim WA",
        "admin.wa_templates" => "Ubah template WA resmi",
        other => other,
    }
}

fn meta_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(meta_text).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    }
}

/// Number · total · change · from → to · note · Pro end · reason, as the Next panel shows them.
fn detail(meta: Option<&Value>) -> String {
    let Some(m) = meta else { return String::new() };
    let mut parts: Vec<String> = Vec::new();
    if let Some(n) = m.get("number").and_then(Value::as_str) {
        parts.push(n.to_owned());
    }
    if let Some(t) = m.get("total").and_then(Value::as_i64) {
        parts.push(rupiah(t));
    }
    if let Some(c) = m.get("change").and_then(Value::as_str) {
        parts.push(c.replacen('_', " ", 1));
    }
    if let Some(to) = m.get("to").filter(|v| v.is_string() || v.is_array()) {
        parts.push(format!(
            "{} → {}",
            m.get("from").map(meta_text).unwrap_or_default(),
            meta_text(to)
        ));
    }
    if let Some(n) = m.get("note").and_then(Value::as_str) {
        parts.push(n.to_owned());
    }
    if let Some(p) = m.get("proUntil").and_then(Value::as_str) {
        parts.push(format!("Pro sampai {}", p.get(..10).unwrap_or(p)));
    }
    if let Some(r) = m.get("reason").and_then(Value::as_str) {
        parts.push(format!("Alasan: {r}"));
    }
    parts.join(" · ")
}

pub async fn index() -> laravel::Result<View> {
    head::merge(Head::new().title("Audit log · Super-admin").robots(Robots::None));
    let entries: Vec<AuditRowView> = admin::admin_audit(100)
        .await?
        .into_iter()
        .map(|row| {
            let mut line = format!(
                "{} · {} WITA",
                row.actor_name.as_deref().unwrap_or("-"),
                format_datetime_tz(row.log.created_at, ADMIN_TZ)
            );
            let extra = detail(row.log.meta.as_ref());
            if !extra.is_empty() {
                line.push_str(&format!(" · {extra}"));
            }
            AuditRowView {
                id: row.log.id,
                title: format!(
                    "{} · {}",
                    action_label(&row.log.action),
                    row.shop_name.as_deref().unwrap_or("Platform")
                ),
                line,
            }
        })
        .collect();
    Ok(view("admin.audit", data! { entries, admin_nav => "audit" }))
}
