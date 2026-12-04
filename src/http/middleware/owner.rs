use laravel::http::{Next, Request, Response, middleware};

use crate::models::User;
use crate::support::tenant::ShopScope;

/// Rejects staff with 403 before any form validation runs; users without a shop fall through to the handler.
#[middleware]
pub async fn owner_only(request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = request.user::<User>().await? {
        let session = request.session()?;
        if let Ok(scope) = ShopScope::resolve_active(&user, session).await {
            scope.require_owner()?;
        }
    }

    Ok(next.run(request).await)
}
