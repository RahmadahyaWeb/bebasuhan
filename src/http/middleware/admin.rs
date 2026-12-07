use laravel::http::{Next, Request, Response, middleware};
use laravel::view;

use crate::actions::{admin, standee};
use crate::models::User;

/// Every admin page and action: a signed-in, verified `users.is_admin` account. Others get 403.
#[middleware]
pub async fn admin_only(request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = request.user::<User>().await? else {
        return Err(laravel::abort(403));
    };
    share_chrome(&user).await?;

    Ok(next.run(request).await)
}

/// Checks the account and shares the header's name and queue badges with every admin view.
pub async fn share_chrome(user: &User) -> laravel::Result<()> {
    if !user.is_admin || user.email_verified_at.is_none() {
        return Err(laravel::abort(403));
    }
    view::share("admin_user_name", user.name.clone());
    view::share("admin_pending_invoices", admin::pending_invoice_count().await?);
    view::share("admin_new_standees", standee::new_request_count().await?);
    Ok(())
}
