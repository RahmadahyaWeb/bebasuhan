use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::{self, Head, Robots};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::audit;
use crate::http::handlers::dashboard;
use crate::models::{ShopWaTemplate, User};
use crate::support::format::rupiah;
use crate::support::tenant::ShopScope;
use crate::support::wa_templates::{
    CUSTOMER_NOTICE_EVENTS, ManualTemplates, WA_TEMPLATE_MAX_LEN, normalize_shop_template_input, shop_track_url,
    time_greeting_period, validate_manual_template,
};

#[laravel::input]
#[validate(authenticated)]
pub struct WaTemplatesForm {
    pub tpl_diterima: Option<String>,
    pub tpl_lunas: Option<String>,
    pub tpl_siap_diambil: Option<String>,
    pub tpl_diantar: Option<String>,
    pub tpl_selesai: Option<String>,
}

impl WaTemplatesForm {
    fn raw(&self, key: &str) -> &str {
        match key {
            "diterima" => self.tpl_diterima.as_deref(),
            "lunas" => self.tpl_lunas.as_deref(),
            "siap_diambil" => self.tpl_siap_diambil.as_deref(),
            "diantar" => self.tpl_diantar.as_deref(),
            _ => self.tpl_selesai.as_deref(),
        }
        .unwrap_or("")
    }
}

#[derive(Serialize)]
struct EventView {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    draft: String,
    default_text: &'static str,
    is_custom: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "wa_templates").await?;
    head::merge(Head::new().title("Template WA").robots(Robots::None));

    let saved = ManualTemplates::load(&scope.shop).await?;
    let events: Vec<EventView> = CUSTOMER_NOTICE_EVENTS
        .iter()
        .map(|&event| {
            let custom = saved.get(event).map(str::to_owned);
            EventView {
                key: event.key(),
                label: event.label(),
                description: event.description(),
                is_custom: custom.is_some(),
                draft: custom.unwrap_or_else(|| event.default_manual_template().to_owned()),
                default_text: event.default_manual_template(),
            }
        })
        .collect();

    let sample = serde_json::json!({
        "{nama}": "Dina",
        "{nama_lengkap}": "Dina Kartika",
        "{salam_waktu}": time_greeting_period(&scope.shop.timezone),
        "{toko}": scope.shop.name,
        "{kode}": format!("{}-7Q4M2X", scope.shop.order_prefix),
        "{layanan}": "2 pasang (Deep Clean, Regular Clean)",
        "{total}": rupiah(70_000),
        "{status_bayar}": "Belum bayar",
        "{status_bayar_lunas}": "Lunas",
        "{estimasi}": "Sab, 5 Des",
        "{link_lacak}": shop_track_url(&scope.shop.slug, "CONTOH-TOKEN-LACAK"),
    });

    Ok(view(
        "dashboard.wa_templates.edit",
        data! {
            events,
            sample => sample.to_string(),
            max_len => WA_TEMPLATE_MAX_LEN,
            shop_name => scope.shop.name.clone(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<WaTemplatesForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let entries: Vec<(&'static str, Option<String>)> = CUSTOMER_NOTICE_EVENTS
        .iter()
        .map(|&event| (event.key(), normalize_shop_template_input(event, form.raw(event.key()))))
        .collect();

    for (key, template) in &entries {
        if let Some(msg) = validate_manual_template(template.as_deref()) {
            invalid!(format!("tpl_{key}") => msg);
        }
    }

    db::transaction(async |_| {
        for (key, template) in &entries {
            ShopWaTemplate::query()
                .filter(ShopWaTemplate::shop_id.eq(scope.shop_id) & ShopWaTemplate::event.eq(*key))
                .delete()
                .await?;
            create!(ShopWaTemplate {
                shop: &scope.shop,
                event: *key,
                template: template.clone(),
                updated_at: laravel::now(),
            })
            .await?;
        }
        let customized: Vec<&str> = entries.iter().filter(|(_, t)| t.is_some()).map(|(k, _)| *k).collect();
        audit::record(
            &scope,
            "wa_template.update",
            "shop_wa_template",
            scope.shop_id,
            Some(serde_json::json!({ "customizedEvents": customized })),
        )
        .await?;
        Ok(())
    })
    .await?;

    Ok(redirect!(edit).with("status", "Template WA manual tersimpan."))
}
