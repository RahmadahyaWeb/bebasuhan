use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::{self, Head, Robots};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::View;

use crate::actions::audit;
use crate::http::handlers::dashboard;
use crate::models::{StatusStage, User};
use crate::support::order_status::{MIDDLE_STAGES, OrderStatus, load_shop_stages};
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
pub struct StagesForm {
    #[validate(max_length(40).message("Nama tahap maksimal 40 karakter."))]
    pub label_dicuci: Option<String>,
    #[serde(default)]
    pub active_dicuci: bool,
    #[validate(max_length(40).message("Nama tahap maksimal 40 karakter."))]
    pub label_dikeringkan: Option<String>,
    #[serde(default)]
    pub active_dikeringkan: bool,
    #[validate(max_length(40).message("Nama tahap maksimal 40 karakter."))]
    pub label_qc: Option<String>,
    #[serde(default)]
    pub active_qc: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "stages").await?;
    head::merge(Head::new().title("Tahap status").robots(Robots::None));

    let all_stages = load_shop_stages(scope.shop_id).await?;
    let shown = [
        OrderStatus::Diterima,
        OrderStatus::Dicuci,
        OrderStatus::Dikeringkan,
        OrderStatus::Qc,
        OrderStatus::SiapDiambil,
        OrderStatus::Diantar,
        OrderStatus::Selesai,
    ];
    let stages: Vec<_> = shown
        .into_iter()
        .filter_map(|k| all_stages.iter().find(|s| s.key == k))
        .map(|s| {
            data! {
                key_str => s.key_str,
                label => s.label.clone(),
                default_label => s.default_label,
                active => s.active,
                is_middle => s.key.is_middle(),
            }
        })
        .collect();

    Ok(view("dashboard.stages.edit", data! { stages }))
}

pub async fn update_stages(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<StagesForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;

    let inputs = [
        (OrderStatus::Dicuci, form.label_dicuci, form.active_dicuci),
        (
            OrderStatus::Dikeringkan,
            form.label_dikeringkan,
            form.active_dikeringkan,
        ),
        (OrderStatus::Qc, form.label_qc, form.active_qc),
    ];

    db::transaction(async |_| {
        for (stage, raw_label, active) in inputs {
            debug_assert!(MIDDLE_STAGES.contains(&stage));
            let key = stage.key();
            let clean_label = raw_label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != stage.default_label())
                .map(str::to_owned);

            let existing = StatusStage::for_shop(&scope)
                .filter(StatusStage::stage_key.eq(key))
                .first()
                .await?;

            if let Some(mut row) = existing {
                update!(row {
                    label: clean_label,
                    active,
                })
                .await?;
            } else {
                create!(StatusStage {
                    shop: &scope.shop,
                    stage_key: key,
                    label: clean_label,
                    active,
                })
                .await?;
            }
        }
        audit::record(&scope, "stage.update", "shop", scope.shop_id, None).await?;
        Ok(())
    })
    .await?;

    Ok(redirect!(edit).with("status", "Tahap status tersimpan."))
}
