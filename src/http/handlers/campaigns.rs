use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::campaigns::{self, AutoSetting, ManualCampaignInput};
use crate::actions::customers::shop_tags;
use crate::http::handlers::dashboard;
use crate::models::{Campaign, CampaignKind, User};
use crate::support::campaign_rules::auto_default;
use crate::support::format::{format_date_id, local_date};
use crate::support::segments::Segment;
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct CampaignView {
    id: u64,
    name: String,
    meta: String,
    waiting: usize,
    sent: usize,
}

#[derive(Serialize)]
struct AutoView {
    kind: &'static str,
    title: &'static str,
    when: &'static str,
    active: bool,
    trigger_days: Option<i32>,
    template: String,
    voucher_id: Option<u64>,
}

fn require_pro(scope: &ShopScope) -> laravel::Result<()> {
    if scope.shop.is_pro() {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

/// Campaign list for owner and staff; the owner also gets the new-campaign and automatic forms.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "campaigns").await?;
    head::merge(Head::new().title("Kampanye").robots(Robots::None));

    if !scope.shop.is_pro() {
        return Ok(view("dashboard.campaigns.index", data! { pro => false }));
    }
    let tz = scope.shop.timezone.clone();
    let rows: Vec<CampaignView> = campaigns::list(&scope)
        .await?
        .into_iter()
        .map(|r| {
            let c = &r.campaign;
            let mut meta = c.kind.label().to_owned();
            if let Some(s) = c.target_segment.as_deref().and_then(Segment::parse) {
                meta.push_str(&format!(" · {}", s.label()));
            }
            if let Some(t) = &c.target_tag {
                meta.push_str(&format!(" · #{t}"));
            }
            meta.push_str(&format!(" · {}", format_date_id(local_date(c.created_at, &tz))));
            CampaignView {
                id: c.id,
                name: c.name.clone(),
                meta,
                waiting: r.waiting,
                sent: r.sent,
            }
        })
        .collect();

    let is_owner = scope.is_owner();
    let (tags, vouchers, autos) = if is_owner {
        let autos: Vec<AutoView> = campaigns::auto_settings(&scope)
            .await?
            .into_iter()
            .map(|a| {
                let d = auto_default(a.kind);
                AutoView {
                    kind: a.kind.key(),
                    title: d.name,
                    when: d.help_when,
                    active: a.active,
                    trigger_days: a.trigger_days,
                    template: a.template,
                    voucher_id: a.voucher_id,
                }
            })
            .collect();
        let vouchers: Vec<_> = campaigns::general_vouchers(&scope)
            .await?
            .into_iter()
            .map(|v| data! { id => v.id, code => v.code })
            .collect();
        (shop_tags(scope.shop_id).await?, vouchers, autos)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };

    Ok(view(
        "dashboard.campaigns.index",
        data! {
            pro => true,
            is_owner,
            rows,
            tags,
            vouchers,
            autos,
            segments => Segment::ALL.iter().map(|s| data! { key => s.key(), label => s.label() }).collect::<Vec<_>>(),
            default_template => "Halo {nama}, sudah lama sepatumu nggak mampir. Pakai kode {voucher} untuk order berikutnya ya. Pesan di {link_toko}",
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CampaignForm {
    pub name: Option<String>,
    pub segment: Option<String>,
    pub tag: Option<String>,
    pub template: Option<String>,
    pub voucher_id: Option<u64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<CampaignForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let name = form.name.as_deref().unwrap_or("").trim().to_owned();
    let template = form.template.as_deref().unwrap_or("").trim().to_owned();
    let tag = form.tag.as_deref().unwrap_or("").trim().to_lowercase();
    let voucher_id = form.voucher_id.filter(|v| *v > 0);
    if !(2..=80).contains(&name.chars().count()) {
        invalid!(name => "Nama kampanye 2 sampai 80 karakter.");
    }
    if !(5..=1000).contains(&template.chars().count()) {
        invalid!(template => "Pesan 5 sampai 1.000 karakter.");
    }
    if template.contains("{voucher}") && voucher_id.is_none() {
        invalid!(voucher_id => "Pilih voucher, karena pesan memakai {voucher}.");
    }
    let input = ManualCampaignInput {
        name,
        segment: form.segment.as_deref().and_then(Segment::parse),
        tag: (!tag.is_empty()).then_some(tag),
        template,
        voucher_id,
    };
    match campaigns::create_manual(&scope, input).await? {
        Ok((id, queued)) => Ok(Redirect::to(format!("/kampanye/{id}"))
            .with("status", format!("Antrean kirim dibuat untuk {queued} pelanggan."))),
        Err(msg) => invalid!(voucher_id => msg),
    }
}

/// One campaign's waiting queue. Owner and staff: staff are the ones pressing Kirim (PRD E3).
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_active(&user, session).await?;
    require_pro(&scope)?;
    let campaign = Campaign::for_shop(&scope)
        .filter(Campaign::id.eq(id))
        .first_or_fail()
        .await?;
    dashboard::share_chrome(&request, &user, &scope, "campaigns").await?;
    head::merge(Head::new().title("Antrean kampanye").robots(Robots::None));

    let entries: Vec<_> = campaigns::waiting_queue(&scope, campaign.id)
        .await?
        .into_iter()
        .map(|e| data! { id => e.id, name => e.name, phone => e.phone, message => e.message })
        .collect();
    Ok(view(
        "dashboard.campaigns.show",
        data! {
            campaign => data! { id => campaign.id, name => campaign.name },
            entries,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct AutoCampaignForm {
    pub kind: Option<String>,
    #[serde(default)]
    pub active: bool,
    pub trigger_days: Option<String>,
    pub template: Option<String>,
    pub voucher_id: Option<u64>,
}

/// Saves one automatic campaign (sub-resource of the campaign list). Owner only.
pub async fn update_auto(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<AutoCampaignForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let back = Redirect::to("/kampanye#otomatis");
    let Some(kind) = form
        .kind
        .as_deref()
        .and_then(CampaignKind::parse)
        .filter(|k| *k != CampaignKind::Manual)
    else {
        return Ok(back.with("error", "Jenis kampanye tidak valid."));
    };
    let template = form.template.as_deref().unwrap_or("").trim().to_owned();
    let voucher_id = form.voucher_id.filter(|v| *v > 0);
    let days = form.trigger_days.as_deref().unwrap_or("").trim().parse::<i32>().ok();
    if !(5..=1000).contains(&template.chars().count()) {
        return Ok(back.with("error", "Pesan 5 sampai 1.000 karakter."));
    }
    if kind == CampaignKind::CuciUlang && !days.is_some_and(|d| (7..=365).contains(&d)) {
        return Ok(back.with("error", "Isi jumlah hari 7 sampai 365."));
    }
    if template.contains("{voucher}") && voucher_id.is_none() {
        return Ok(back.with("error", "Pilih voucher, karena pesan memakai {voucher}."));
    }
    let saved = campaigns::save_auto(
        &scope,
        AutoSetting {
            kind,
            active: form.active,
            trigger_days: days,
            template,
            voucher_id,
        },
    )
    .await?;
    if !saved {
        return Ok(back.with("error", "Voucher tidak ditemukan."));
    }
    Ok(back.with("status", format!("{} tersimpan.", auto_default(kind).name)))
}
