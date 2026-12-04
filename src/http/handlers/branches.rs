use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Branch, BranchPolicy, User};
use crate::support::tenant::ShopScope;

#[laravel::input(fills = Branch)]
#[validate(authorize(BranchPolicy::update, route("branch")))]
pub struct UpdateBranch {
    #[validate(required, min_length(2), max_length(100))]
    pub name: String,
    #[validate(max_length(500))]
    pub address: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<Vec<Branch>>> {
    let Some(scope) = ShopScope::resolve(&user, session.get("current_shop_id")).await? else {
        return Err(laravel::abort(404));
    };

    let branches = scope.branches().await?;

    Ok(Json(branches))
}

pub async fn show(Authenticated(user): Authenticated<User>, branch: Branch) -> laravel::Result<Json<Branch>> {
    user.authorize(BranchPolicy::view, &branch).await?;

    Ok(Json(branch))
}

pub async fn update(mut branch: Branch, Valid(input): Valid<UpdateBranch>) -> laravel::Result<Json<Branch>> {
    update!(branch { ..input }).await?;

    Ok(Json(branch))
}
