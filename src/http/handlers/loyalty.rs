use std::collections::{BTreeMap, HashSet};

use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::http::StatusCode;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel::view::View;
use serde::Serialize;

use crate::actions::loyalty::{self, CardDesign, LoyaltyInput, MilestoneInput, MilestoneView, milestone_summary};
use crate::http::handlers::dashboard;
use crate::models::{AfterFullMode, LoyaltyMode, LoyaltyProgram, LoyaltyRewardType, Service, StampIcon, User};
use crate::services::uploads::image_url;
use crate::support::loyalty_rules::CARD_THEME_PRESETS;
use crate::support::shop_rules::is_hex_color;
use crate::support::tenant::ShopScope;

#[laravel::input]
#[validate(authenticated)]
#[derive(Clone)]
pub struct MilestoneForm {
    pub stamp_number: Option<String>,
    pub badge_text: Option<String>,
    pub reward_type: Option<String>,
    pub reward_value: Option<String>,
    pub reward_service_id: Option<String>,
    pub reward_label: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct LoyaltyForm {
    #[serde(default)]
    pub active: bool,
    pub mode: Option<String>,
    pub target_stamps: Option<String>,
    pub after_full_mode: Option<String>,
    pub valid_days: Option<String>,
    pub card_title: Option<String>,
    pub card_bg_color: Option<String>,
    pub card_accent_color: Option<String>,
    pub card_columns: Option<String>,
    pub stamp_icon: Option<String>,
    pub card_note: Option<String>,
    pub milestones: Option<Vec<MilestoneForm>>,
    pub preview_stamps: Option<String>,
}

/// What the edit form shows: the saved program, the defaults, or what the owner just submitted.
#[derive(Clone, Serialize)]
struct FormState {
    active: bool,
    mode: String,
    target_stamps: String,
    after_full_mode: String,
    valid_days: String,
    card_title: String,
    card_bg_color: String,
    card_accent_color: String,
    card_columns: String,
    stamp_icon: String,
    card_note: String,
    milestones: Vec<MilestoneRow>,
}

#[derive(Clone, Serialize)]
struct MilestoneRow {
    stamp_number: String,
    badge_text: String,
    reward_type: String,
    reward_value: String,
    reward_service_id: String,
    reward_label: String,
}

fn key<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn digits(raw: &Option<String>) -> Option<i32> {
    let d: String = raw
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .take(9)
        .collect();
    d.parse().ok()
}

fn text(raw: &Option<String>) -> String {
    raw.as_deref().unwrap_or("").trim().to_owned()
}

impl FormState {
    fn defaults() -> Self {
        Self {
            active: false,
            mode: "per_pasang".into(),
            target_stamps: "10".into(),
            after_full_mode: "auto_reset_carry".into(),
            valid_days: "30".into(),
            card_title: "Kartu Stempel".into(),
            card_bg_color: "#173558".into(),
            card_accent_color: "#ea580c".into(),
            card_columns: "5".into(),
            stamp_icon: "check".into(),
            card_note: String::new(),
            milestones: Vec::new(),
        }
    }

    fn of(p: &LoyaltyProgram, milestones: &[MilestoneView]) -> Self {
        Self {
            active: p.active,
            mode: key(p.mode),
            target_stamps: p.target_stamps.to_string(),
            after_full_mode: key(p.after_full_mode),
            valid_days: p.valid_days.to_string(),
            card_title: p.card_title.clone(),
            card_bg_color: p.card_bg_color.clone(),
            card_accent_color: p.card_accent_color.clone(),
            card_columns: p.card_columns.to_string(),
            stamp_icon: key(p.stamp_icon),
            card_note: p.card_note.clone().unwrap_or_default(),
            milestones: milestones
                .iter()
                .map(|m| MilestoneRow {
                    stamp_number: m.stamp_number.to_string(),
                    badge_text: m.badge_text.clone(),
                    reward_type: key(m.reward_type),
                    reward_value: m.reward_value.to_string(),
                    reward_service_id: m.reward_service_id.map(|i| i.to_string()).unwrap_or_default(),
                    reward_label: m.reward_label.clone(),
                })
                .collect(),
        }
    }

    fn from_form(f: &LoyaltyForm) -> Self {
        Self {
            active: f.active,
            mode: text(&f.mode),
            target_stamps: text(&f.target_stamps),
            after_full_mode: text(&f.after_full_mode),
            valid_days: text(&f.valid_days),
            card_title: text(&f.card_title),
            card_bg_color: text(&f.card_bg_color),
            card_accent_color: text(&f.card_accent_color),
            card_columns: text(&f.card_columns),
            stamp_icon: text(&f.stamp_icon),
            card_note: text(&f.card_note),
            milestones: f
                .milestones
                .iter()
                .flatten()
                .map(|m| MilestoneRow {
                    stamp_number: text(&m.stamp_number),
                    badge_text: text(&m.badge_text),
                    reward_type: text(&m.reward_type),
                    reward_value: text(&m.reward_value),
                    reward_service_id: text(&m.reward_service_id),
                    reward_label: text(&m.reward_label),
                })
                // a row the owner left (or cleared to) blank is not a milestone
                .filter(|m| !(m.stamp_number.is_empty() && m.badge_text.is_empty() && m.reward_label.is_empty()))
                .collect(),
        }
    }

    fn mode(&self) -> LoyaltyMode {
        if self.mode == "per_order" {
            LoyaltyMode::PerOrder
        } else {
            LoyaltyMode::PerPasang
        }
    }

    fn after_full(&self) -> AfterFullMode {
        match self.after_full_mode.as_str() {
            "auto_reset" => AfterFullMode::AutoReset,
            "stop" => AfterFullMode::Stop,
            _ => AfterFullMode::AutoResetCarry,
        }
    }

    fn icon(&self) -> StampIcon {
        match self.stamp_icon.as_str() {
            "star" => StampIcon::Star,
            "sparkle" => StampIcon::Sparkle,
            "logo" => StampIcon::Logo,
            _ => StampIcon::Check,
        }
    }

    /// Best-effort design for the live preview: anything invalid falls back to a safe value.
    fn preview_design(&self) -> CardDesign {
        let target = self
            .target_stamps
            .parse()
            .ok()
            .filter(|t| (2..=30).contains(t))
            .unwrap_or(10);
        CardDesign {
            mode: self.mode(),
            target_stamps: target,
            after_full_mode: self.after_full(),
            card_title: if self.card_title.is_empty() {
                "Kartu Stempel".into()
            } else {
                self.card_title.clone()
            },
            card_bg_color: Some(self.card_bg_color.to_lowercase())
                .filter(|c| is_hex_color(c))
                .unwrap_or_else(|| "#173558".into()),
            card_accent_color: Some(self.card_accent_color.to_lowercase())
                .filter(|c| is_hex_color(c))
                .unwrap_or_else(|| "#ea580c".into()),
            card_columns: self
                .card_columns
                .parse()
                .ok()
                .filter(|c| (3..=6).contains(c))
                .unwrap_or(5),
            stamp_icon: self.icon(),
            card_note: (!self.card_note.is_empty()).then(|| self.card_note.clone()),
        }
    }

    fn preview_milestones(&self, target: i32) -> Vec<MilestoneView> {
        let mut out: Vec<MilestoneView> = self
            .milestones
            .iter()
            .filter_map(|m| {
                let n: i32 = m.stamp_number.parse().ok().filter(|n| (1..=target).contains(n))?;
                let reward_type = reward_type(&m.reward_type);
                let value = m.reward_value.parse().unwrap_or(0);
                Some(MilestoneView {
                    stamp_number: n,
                    badge_text: m.badge_text.clone(),
                    reward_type,
                    reward_value: value,
                    reward_service_id: m.reward_service_id.parse().ok(),
                    summary: milestone_summary(reward_type, value, &m.reward_label),
                    reward_label: m.reward_label.clone(),
                })
            })
            .collect();
        out.sort_by_key(|m| m.stamp_number);
        out.dedup_by_key(|m| m.stamp_number);
        out
    }
}

fn reward_type(raw: &str) -> LoyaltyRewardType {
    match raw {
        "nominal" => LoyaltyRewardType::Nominal,
        "gratis_layanan" => LoyaltyRewardType::GratisLayanan,
        _ => LoyaltyRewardType::Persen,
    }
}

/// Same rules and messages as the Next.js action; the first problem per field is reported.
fn validate(state: &FormState) -> Result<LoyaltyInput, BTreeMap<&'static str, String>> {
    let mut errors = BTreeMap::new();
    let target = state.target_stamps.parse::<i32>().ok().filter(|t| (2..=30).contains(t));
    let days = state.valid_days.parse::<i32>().ok().filter(|d| (1..=365).contains(d));
    let cols = state.card_columns.parse::<i32>().ok().filter(|c| (3..=6).contains(c));
    if target.is_none() {
        errors.insert("target_stamps", "Isi 2 sampai 30 slot stempel.".into());
    }
    if days.is_none() {
        errors.insert("valid_days", "Isi 1 sampai 365 hari.".into());
    }
    if !(2..=60).contains(&state.card_title.chars().count()) {
        errors.insert("card_title", "Isi judul kartu 2 sampai 60 karakter.".into());
    }
    if !is_hex_color(&state.card_bg_color) {
        errors.insert("card_bg_color", "Pilih warna latar kartu yang valid.".into());
    }
    if !is_hex_color(&state.card_accent_color) {
        errors.insert("card_accent_color", "Pilih warna aksen stempel yang valid.".into());
    }
    if cols.is_none() {
        errors.insert("card_columns", "Pilih 3 sampai 6 kolom.".into());
    }
    if state.card_note.chars().count() > 240 {
        errors.insert("card_note", "Catatan maksimal 240 karakter.".into());
    }

    let mut milestones = Vec::new();
    let mut seen = HashSet::new();
    for (i, m) in state.milestones.iter().enumerate() {
        let max = target.unwrap_or(30);
        let slot = m.stamp_number.parse::<i32>().ok().filter(|n| *n >= 1 && *n <= max);
        let Some(slot) = slot else {
            errors.insert(
                "milestones",
                format!("Nomor slot hadiah #{} harus di antara 1 sampai {max}.", i + 1),
            );
            break;
        };
        if !seen.insert(slot) {
            errors.insert(
                "milestones",
                format!("Slot ke-{slot} punya lebih dari satu hadiah. Pilih nomor slot yang berbeda."),
            );
            break;
        }
        if !(1..=12).contains(&m.badge_text.chars().count()) {
            errors.insert(
                "milestones",
                format!("Teks badge di slot ke-{slot} wajib diisi (maks 12 karakter)."),
            );
            break;
        }
        if !(2..=80).contains(&m.reward_label.chars().count()) {
            errors.insert(
                "milestones",
                format!("Keterangan hadiah di slot ke-{slot} harus 2 sampai 80 karakter."),
            );
            break;
        }
        let kind = reward_type(&m.reward_type);
        let value = m.reward_value.parse::<i32>().ok();
        let service_id = m.reward_service_id.parse::<u64>().ok().filter(|id| *id > 0);
        let money_ok = value.is_some_and(|v| (100..=10_000_000).contains(&v));
        match kind {
            LoyaltyRewardType::Persen if !value.is_some_and(|v| (1..=100).contains(&v)) => {
                errors.insert(
                    "milestones",
                    format!("Persentase diskon di slot ke-{slot} harus 1 sampai 100."),
                );
                break;
            }
            LoyaltyRewardType::Nominal if !money_ok => {
                errors.insert(
                    "milestones",
                    format!("Nominal potongan di slot ke-{slot} minimal Rp100."),
                );
                break;
            }
            LoyaltyRewardType::GratisLayanan if service_id.is_none() && !money_ok => {
                errors.insert(
                    "milestones",
                    format!("Pilih layanan atau isi nilai hadiah (Rp) di slot ke-{slot}."),
                );
                break;
            }
            _ => {}
        }
        milestones.push(MilestoneInput {
            stamp_number: slot,
            badge_text: m.badge_text.clone(),
            reward_type: kind,
            reward_value: value.unwrap_or(0).max(0),
            reward_service_id: service_id,
            reward_label: m.reward_label.clone(),
        });
    }
    if state.active && milestones.is_empty() && !errors.contains_key("milestones") {
        errors.insert(
            "milestones",
            "Tambahkan minimal 1 hadiah di kartu sebelum mengaktifkan program stempel.".into(),
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(LoyaltyInput {
        active: state.active,
        mode: state.mode(),
        target_stamps: target.unwrap_or(10),
        valid_days: days.unwrap_or(30),
        after_full_mode: state.after_full(),
        card_title: state.card_title.clone(),
        card_bg_color: state.card_bg_color.to_lowercase(),
        card_accent_color: state.card_accent_color.to_lowercase(),
        card_columns: cols.unwrap_or(5),
        stamp_icon: state.icon(),
        card_note: (!state.card_note.is_empty()).then(|| state.card_note.clone()),
        milestones,
    })
}

#[derive(Serialize)]
struct PreviewData {
    card: loyalty::StampCardView,
    preview_stamps: i32,
    shop_name: String,
    logo_url: String,
}

fn preview_data(scope: &ShopScope, state: &FormState, stamps: Option<i32>) -> PreviewData {
    let design = state.preview_design();
    let target = design.target_stamps;
    let stamps = stamps.unwrap_or(target.min(3)).clamp(0, target);
    PreviewData {
        card: loyalty::build_card(&design, state.preview_milestones(target), stamps, false),
        preview_stamps: stamps,
        shop_name: scope.shop.name.clone(),
        logo_url: scope.shop.logo.as_deref().map(image_url).unwrap_or_default(),
    }
}

async fn render(
    request: &Request,
    user: &User,
    scope: &ShopScope,
    state: FormState,
    errors: BTreeMap<&'static str, String>,
) -> laravel::Result<View> {
    dashboard::share_chrome(request, user, scope, "loyalty").await?;
    head::merge(Head::new().title("Kartu stempel").robots(Robots::None));
    let services: Vec<_> = Service::query()
        .filter(Service::shop_id.eq(scope.shop_id) & Service::active.eq(true))
        .order_by(Service::sort_order.asc())
        .get()
        .await?
        .into_iter()
        .map(|s| data! { id => s.id, name => s.name, price => s.price })
        .collect();
    let preview = preview_data(scope, &state, None);
    Ok(view(
        "dashboard.loyalty.edit",
        data! {
            pro => true,
            state,
            form_errors => errors,
            services,
            preview,
            has_logo => scope.shop.logo.is_some(),
            shop_accent => scope.shop.accent_color.clone(),
            presets => CARD_THEME_PRESETS.iter().map(|(name, bg, accent)| data! { name, bg, accent }).collect::<Vec<_>>(),
        },
    ))
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    if !scope.shop.is_pro() {
        dashboard::share_chrome(&request, &user, &scope, "loyalty").await?;
        head::merge(Head::new().title("Kartu stempel").robots(Robots::None));
        return Ok(view("dashboard.loyalty.edit", data! { pro => false }));
    }
    let state = match LoyaltyProgram::first_where(LoyaltyProgram::shop_id.eq(scope.shop_id)).await? {
        Some(p) => FormState::of(&p, &loyalty::load_milestones(scope.shop_id, &p).await?),
        None => FormState::defaults(),
    };
    render(&request, &user, &scope, state, BTreeMap::new()).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<LoyaltyForm>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    let state = FormState::from_form(&form);
    match validate(&state) {
        Ok(input) => {
            loyalty::save_settings(&scope, input).await?;
            Ok(redirect!(edit)
                .with("status", "Kartu stempel disimpan.")
                .into_response())
        }
        Err(errors) => {
            let page = render(&request, &user, &scope, state, errors).await?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, page).into_response())
        }
    }
}

/// Live preview partial for the settings form (pro.ts posts the form here as the owner types).
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<LoyaltyForm>,
) -> laravel::Result<View> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    let stamps = digits(&form.preview_stamps);
    let state = FormState::from_form(&form);
    let p = preview_data(&scope, &state, stamps);
    Ok(view("dashboard.loyalty.preview", data! { preview => p }))
}
