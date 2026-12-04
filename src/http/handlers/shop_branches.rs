use laravel::auth::Authenticated;
use laravel::head::{self, Head, Robots};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::actions::branches;
use crate::http::handlers::dashboard;
use crate::models::{Order, User};
use crate::support::tenant::{ACTIVE_BRANCH_SESSION_KEY, ShopScope};

#[laravel::input]
#[validate(authenticated)]
pub struct BranchForm {
    #[validate(required.message("Nama cabang harus 2 sampai 100 karakter."))]
    pub name: String,
    pub address: Option<String>,
    pub whatsapp: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ActiveBranchForm {
    pub branch_id: Option<u64>,
}

#[derive(Serialize)]
struct BranchRow {
    id: u64,
    name: String,
    address: Option<String>,
    whatsapp: Option<String>,
    order_count: u64,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<View> {
    let session = request.session()?;
    let scope = ShopScope::resolve_owner(&user, session).await?;
    dashboard::share_chrome(&request, &user, &scope, "branches").await?;
    head::merge(Head::new().title("Cabang").robots(Robots::None));

    let mut rows = Vec::new();
    for b in scope.branches().await? {
        let order_count = Order::query()
            .filter(Order::shop_id.eq(scope.shop_id) & Order::branch_id.eq(b.id))
            .count()
            .await?;
        rows.push(BranchRow {
            id: b.id,
            name: b.name,
            address: b.address,
            whatsapp: b.whatsapp,
            order_count,
        });
    }
    let can_add = scope.shop.is_pro() || rows.is_empty();

    Ok(view(
        "dashboard.branches.index",
        data! { branches => rows, can_add, is_pro => scope.shop.is_pro() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<BranchForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let fields = match branches::parse_fields(&form.name, form.address.as_deref(), form.whatsapp.as_deref()) {
        Ok(f) => f,
        Err((field, msg)) => invalid!(field.to_owned() => msg),
    };
    let name = fields.name.clone();
    match branches::create_branch(&scope, fields).await? {
        Ok(_) => Ok(redirect!(index).with("status", format!("Cabang \"{name}\" ditambahkan."))),
        Err(msg) => Ok(redirect!(index).with("error", msg)),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
    Valid(form): Valid<BranchForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let fields = match branches::parse_fields(&form.name, form.address.as_deref(), form.whatsapp.as_deref()) {
        Ok(f) => f,
        Err((field, msg)) => invalid!(field.to_owned() => msg),
    };
    if !branches::update_branch(&scope, id, fields).await? {
        return Err(laravel::abort(404));
    }
    Ok(redirect!(index).with("status", "Data cabang disimpan."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    session: Session,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    match branches::delete_branch(&scope, id).await? {
        Ok(()) => {
            if session.get::<u64>(ACTIVE_BRANCH_SESSION_KEY) == Some(id) {
                session.forget(ACTIVE_BRANCH_SESSION_KEY);
            }
            Ok(redirect!(index).with("status", "Cabang dihapus."))
        }
        Err(msg) => Ok(redirect!(index).with("error", msg)),
    }
}

/// Branch switcher: empty value = all branches. Staff locked to a branch keep it regardless.
pub async fn switch(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<ActiveBranchForm>,
) -> laravel::Result<Redirect> {
    let scope = ShopScope::resolve_active(&user, &session).await?;
    match form.branch_id {
        Some(id) if scope.branches().await?.iter().any(|b| b.id == id) => session.put(ACTIVE_BRANCH_SESSION_KEY, id),
        Some(_) => return Err(laravel::abort(404)),
        None => session.forget(ACTIVE_BRANCH_SESSION_KEY),
    }
    Ok(Redirect::back())
}
