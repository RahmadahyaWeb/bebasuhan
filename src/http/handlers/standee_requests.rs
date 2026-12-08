use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;
use serde::Serialize;

use crate::actions::standee::{self, StandeeInput};
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::dashboard;
use crate::models::{Branch, User};
use crate::support::format::{format_date_id, local_date};
use crate::support::host::admin_origin;
use crate::support::tenant::ShopScope;

#[derive(Serialize)]
struct BranchOption {
    id: u64,
    name: String,
    address: String,
    free_left: i32,
}

#[derive(Serialize)]
struct RequestView {
    quantity: i32,
    free_quantity: i32,
    branch_name: String,
    created_label: String,
    admin_note: Option<String>,
    status_label: &'static str,
}

/// "Pesan standee": the owner's request form and the requests sent so far (PRD E7).
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "reviews").await?;
    head::merge(Head::new().title("Pesan standee").robots(Robots::None));

    let tz = scope.shop.timezone.clone();
    let free_left = standee::free_left_by_branch(&scope.shop, laravel::now().into()).await?;
    let branches: Vec<BranchOption> = Branch::query()
        .filter(Branch::shop_id.eq(scope.shop_id))
        .order_by(Branch::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|b| BranchOption {
            free_left: free_left.get(&b.id).copied().unwrap_or(0),
            id: b.id,
            name: b.name,
            address: b.address.unwrap_or_default(),
        })
        .collect();
    let default_address = branches.first().map(|b| b.address.clone()).unwrap_or_default();
    let requests: Vec<RequestView> = standee::requests_for_shop(&scope)
        .await?
        .into_iter()
        .map(|r| RequestView {
            quantity: r.quantity,
            free_quantity: r.free_quantity,
            branch_name: r.branch.name.clone(),
            created_label: format_date_id(local_date(r.created_at, &tz)),
            admin_note: r.admin_note.clone(),
            status_label: r.status.owner_label(),
        })
        .collect();
    let has_place_id = scope.shop.google_place_id.as_deref().is_some_and(|p| !p.is_empty());

    Ok(view(
        "dashboard.reviews.standee",
        data! { branches, requests, has_place_id, default_name => user.name.clone(), default_address },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StandeeForm {
    pub branch_id: Option<String>,
    pub quantity: Option<String>,
    pub recipient_name: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<StandeeForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let scope = ShopScope::resolve_owner(&user, request.session()?).await?;
    // Each request alerts the super-admin by WA and email.
    if rate_limit::attempt(&format!("standee:{}", scope.shop_id), Limit::per_hour(5))
        .await?
        .is_err()
    {
        invalid!(quantity => "Terlalu banyak permintaan. Coba lagi nanti.");
    }
    let config = laravel::config();
    let admin_url = admin_origin(&request.origin(), &config.section::<JanjiyanConfig>().root_domain);
    let field = |v: &Option<String>| v.clone().unwrap_or_default();
    let (branch_id, quantity, name, phone, address) = (
        field(&form.branch_id),
        field(&form.quantity),
        field(&form.recipient_name),
        field(&form.phone),
        field(&form.address),
    );
    let input = StandeeInput {
        branch_id: &branch_id,
        quantity: &quantity,
        recipient_name: &name,
        phone: &phone,
        address: &address,
    };
    match standee::create_request(&scope, input, &admin_url).await? {
        Ok(_) => Ok(Redirect::to("/ulasan/standee").with(
            "status",
            "Permintaan terkirim. Bebasuhan akan menghubungi lewat WA untuk harga dan ongkir.",
        )),
        Err((key, msg)) => match key {
            "branch_id" => invalid!(branch_id => msg),
            "recipient_name" => invalid!(recipient_name => msg),
            "phone" => invalid!(phone => msg),
            "address" => invalid!(address => msg),
            _ => invalid!(quantity => msg),
        },
    }
}
