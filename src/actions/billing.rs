use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use crate::actions::wa::{self, EnqueueWaInput};
use crate::config::janjiyan::JanjiyanConfig;
use crate::mail::InvoiceProofAlertMail;
use crate::models::{Branch, InvoiceStatus, ProPeriod, Shop, SubscriptionPayment, WaMessageKind};
use crate::services::{qris, uploads};
use crate::support::format::{local_date, rupiah};
use crate::support::order_code::new_order_code;
use crate::support::shop_rules::normalize_whatsapp;
use crate::support::tenant::ShopScope;

/// Pro price per branch (PRD 2.4, Dec 2026 decision). Yearly = 10 × monthly, "gratis 2 bulan".
pub const PRO_MONTHLY: i32 = 129_000;
pub const PRO_YEARLY: i32 = 1_290_000;
pub const MAX_BILLED_BRANCHES: i32 = 50;
pub const INVOICE_TTL_DAYS: i64 = 3;

pub fn unit_price(period: ProPeriod) -> i32 {
    match period {
        ProPeriod::Bulanan => PRO_MONTHLY,
        ProPeriod::Tahunan => PRO_YEARLY,
    }
}

pub fn period_label(period: ProPeriod) -> &'static str {
    match period {
        ProPeriod::Bulanan => "Bulanan",
        ProPeriod::Tahunan => "Tahunan",
    }
}

pub fn parse_period(raw: &str) -> Option<ProPeriod> {
    match raw {
        "bulanan" => Some(ProPeriod::Bulanan),
        "tahunan" => Some(ProPeriod::Tahunan),
        _ => None,
    }
}

/// BSH-2612-7Q4M2X: platform prefix, year+month in Jakarta time, 6 characters without look-alikes.
pub fn new_invoice_number(now: Timestamp) -> String {
    let date = local_date(now, "Asia/Jakarta");
    let code = new_order_code("BSH");
    format!("BSH-{:02}{:02}-{}", date.year() % 100, date.month(), &code[4..])
}

pub async fn branch_count(shop_id: u64) -> laravel::Result<i32> {
    let n = Branch::query().filter(Branch::shop_id.eq(shop_id)).count().await?;
    Ok(i32::try_from(n).unwrap_or(i32::MAX))
}

pub struct BillingOverview {
    pub branch_count: i32,
    /// Unpaid or under-review invoice, if any.
    pub open: Option<SubscriptionPayment>,
    /// Latest 12, newest first, with `status` already resolved through `effective_status`.
    pub history: Vec<SubscriptionPayment>,
}

pub async fn overview(scope: &ShopScope) -> laravel::Result<BillingOverview> {
    let now: Timestamp = laravel::now().into();
    let history: Vec<SubscriptionPayment> = SubscriptionPayment::for_shop(scope)
        .order_by(SubscriptionPayment::created_at.desc())
        .order_by(SubscriptionPayment::id.desc())
        .limit(12)
        .get()
        .await?
        .into_iter()
        .map(|mut inv| {
            inv.status = inv.effective_status(now);
            inv
        })
        .collect();
    let open = history
        .iter()
        .find(|i| {
            matches!(
                i.status,
                InvoiceStatus::MenungguBayar | InvoiceStatus::MenungguVerifikasi
            )
        })
        .cloned();
    Ok(BillingOverview {
        branch_count: branch_count(scope.shop_id).await?,
        open,
        history,
    })
}

/// Owner picks period and branch count; price and total are computed here, never taken from the browser.
/// Branch count is at least the shop's current branches (owner's decision, 29 Nov 2026).
pub async fn create_invoice(
    scope: &ShopScope,
    raw_period: &str,
    raw_branches: &str,
) -> laravel::Result<Result<SubscriptionPayment, String>> {
    let Some(period) = parse_period(raw_period) else {
        return Ok(Err("Pilih bulanan atau tahunan.".to_owned()));
    };
    let min_branches = branch_count(scope.shop_id).await?.max(1);
    let branches = raw_branches.trim().parse::<i32>().ok();
    let Some(branches) = branches.filter(|n| (min_branches..=MAX_BILLED_BRANCHES).contains(n)) else {
        return Ok(Err(format!(
            "Jumlah cabang minimal {min_branches} (cabang toko sekarang), maksimal {MAX_BILLED_BRANCHES}."
        )));
    };

    db::transaction(async |_| {
        // Lock the shop row so two clicks cannot open two invoices.
        Shop::query()
            .filter(Shop::id.eq(scope.shop_id))
            .lock_for_update()
            .first()
            .await?;
        let open = SubscriptionPayment::for_shop(scope)
            .filter(SubscriptionPayment::status.is_in(vec![
                InvoiceStatus::MenungguBayar,
                InvoiceStatus::MenungguVerifikasi,
            ]))
            .get()
            .await?;
        if open.iter().any(|i| i.status == InvoiceStatus::MenungguVerifikasi) {
            return Ok(Err(
                "Bukti bayar tagihan sebelumnya sedang dicek. Tunggu hasilnya dulu, ya.".to_owned(),
            ));
        }
        // A new choice replaces an unpaid invoice; the old QRIS amount must never be paid by mistake.
        if !open.is_empty() {
            update!(SubscriptionPayment::for_shop(scope).filter(SubscriptionPayment::status.eq(InvoiceStatus::MenungguBayar)) {
                status: InvoiceStatus::Kedaluwarsa,
            })
            .await?;
        }

        let now: Timestamp = laravel::now().into();
        let mut number = new_invoice_number(now);
        while SubscriptionPayment::query()
            .filter(SubscriptionPayment::number.eq(&number))
            .count()
            .await?
            > 0
        {
            number = new_invoice_number(now);
        }
        let price = unit_price(period);
        let invoice = create!(SubscriptionPayment {
            shop_id: scope.shop_id,
            number,
            period,
            branch_count: branches,
            unit_price: price,
            total: price * branches,
            status: InvoiceStatus::MenungguBayar,
            expires_at: now + (24 * INVOICE_TTL_DAYS).hours(),
            created_by: Some(scope.user_id),
        })
        .await?;
        Ok(Ok(invoice))
    })
    .await
}

#[derive(Serialize)]
pub struct InvoiceQris {
    pub merchant_name: String,
    pub qr_data_url: String,
}

/// Bebasuhan's dynamic QRIS for the exact invoice total. None when not configured or invalid; bank stays.
pub fn invoice_qris(total: i32) -> Option<InvoiceQris> {
    let cfg = laravel::config();
    let raw = cfg.section::<JanjiyanConfig>().qris_static.clone()?;
    let dynamic = qris::to_dynamic_qris(raw.trim(), i64::from(total)).ok()?;
    let qr_data_url = qris::render_qr_png_data_url(&dynamic.qris).ok()?;
    Some(InvoiceQris {
        merchant_name: dynamic.merchant_name,
        qr_data_url,
    })
}

#[derive(Serialize)]
pub struct BankAccount {
    pub bank: String,
    pub number: String,
    pub holder: String,
}

pub fn bank_account() -> Option<BankAccount> {
    let cfg = laravel::config();
    let c = cfg.section::<JanjiyanConfig>();
    let pick = |v: &Option<String>| v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    Some(BankAccount {
        bank: pick(&c.bank_name)?,
        number: pick(&c.bank_account)?,
        holder: pick(&c.bank_holder)?,
    })
}

/// Proof for an unpaid, unexpired invoice of this shop → menunggu_verifikasi, then the super-admin hears
/// about it by WA (queued in the same transaction) and email (after commit; a failed email is only logged).
pub async fn upload_invoice_proof(
    scope: &ShopScope,
    invoice_id: u64,
    proof_path: &str,
    admin_url: &str,
) -> laravel::Result<Option<Result<(), &'static str>>> {
    if !uploads::is_upload_key(proof_path) || !proof_path.starts_with("billing/") {
        return Ok(Some(Err("File bukti pembayaran tidak valid.")));
    }

    let res = db::transaction(async |_| {
        let Some(mut inv) = SubscriptionPayment::for_shop(scope)
            .filter(SubscriptionPayment::id.eq(invoice_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };
        let now: Timestamp = laravel::now().into();
        if inv.status != InvoiceStatus::MenungguBayar {
            return Ok(Some(Err("Tagihan ini sudah tidak menunggu pembayaran.")));
        }
        if inv.expires_at <= now {
            return Ok(Some(Err("Tagihan ini sudah kedaluwarsa. Buat tagihan baru, ya.")));
        }
        update!(inv {
            status: InvoiceStatus::MenungguVerifikasi,
            proof_path: Some(proof_path.to_owned()),
            proof_uploaded_at: Some(now),
        })
        .await?;

        let cfg = laravel::config();
        if let Some(phone) = cfg
            .section::<JanjiyanConfig>()
            .super_admin_wa_phone
            .as_deref()
            .and_then(normalize_whatsapp)
        {
            wa::enqueue(EnqueueWaInput {
                shop_id: Some(scope.shop_id),
                order_id: None,
                to_phone: phone,
                kind: WaMessageKind::SystemAlert,
                body: format!(
                    "[Bebasuhan] Bukti bayar tagihan {} dari {}: {} ({}, {} cabang). Cek mutasi lalu aktifkan di panel admin.",
                    inv.number,
                    scope.shop.name,
                    rupiah(i64::from(inv.total)),
                    period_label(inv.period),
                    inv.branch_count,
                ),
            })
            .await?;
        }
        Ok(Some(Ok(inv)))
    })
    .await?;

    let Some(res) = res else { return Ok(None) };
    let inv = match res {
        Ok(inv) => inv,
        Err(msg) => return Ok(Some(Err(msg))),
    };

    let cfg = laravel::config();
    let admin_email = cfg
        .section::<JanjiyanConfig>()
        .super_admin_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(email) = admin_email
        && let Err(err) = mail::to(email.as_str())
            .send(InvoiceProofAlertMail {
                number: inv.number.clone(),
                shop_name: scope.shop.name.clone(),
                shop_slug: scope.shop.slug.clone(),
                total: rupiah(i64::from(inv.total)),
                period: period_label(inv.period).to_owned(),
                branch_count: inv.branch_count,
                admin_url: format!("{admin_url}/tagihan"),
            })
            .await
    {
        tracing::error!(%err, "Failed to email super-admin about an invoice proof");
    }
    Ok(Some(Ok(())))
}

/// Unpaid invoices past their 3 days expire (PRD F1). Invoices with a proof under review are untouched.
pub async fn expire_invoices() -> laravel::Result<u64> {
    let now: Timestamp = laravel::now().into();
    update!(SubscriptionPayment::query().filter(
        SubscriptionPayment::status.eq(InvoiceStatus::MenungguBayar) & SubscriptionPayment::expires_at.le(now)
    ) {
        status: InvoiceStatus::Kedaluwarsa,
    })
    .await
}
