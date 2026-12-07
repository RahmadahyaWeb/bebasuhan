use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::middleware::site::current_site;
use crate::models::{Order, OrderPhoto, PaymentProof, Shop, ShopMember, ShopRole, SubscriptionPayment, User};
use crate::services::uploads::{self, UploadKind};
use crate::support::host::Site;
use crate::support::order_code::is_valid_track_token;

#[laravel::query]
pub struct FileQuery {
    pub t: Option<String>,
}

pub async fn show(
    auth: Auth<User>,
    Query(query): Query<FileQuery>,
    Params((kind_str, name)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let key = format!("{kind_str}/{name}");
    let Some(kind) = UploadKind::parse(&kind_str) else {
        return Err(laravel::abort(404));
    };

    if !uploads::is_upload_key(&key) {
        return Err(laravel::abort(404));
    }

    if !kind.is_public() {
        let allowed = match kind {
            UploadKind::Order => authorize_order_photo(&auth, &key, query.t.as_deref()).await?,
            UploadKind::Proof | UploadKind::Billing => authorize_private_shop_file(&auth, kind, &key).await?,
            _ => false,
        };

        if !allowed {
            return Err(laravel::abort(404));
        }
    }

    let Some(bytes) = uploads::read_image(&key).await? else {
        return Err(laravel::abort(404));
    };

    let cache_control = if kind.is_public() {
        "public, max-age=31536000, immutable"
    } else if matches!(kind, UploadKind::Proof | UploadKind::Billing) {
        "private, no-store"
    } else {
        "private, max-age=3600"
    };

    Ok(bytes
        .with_headers([
            ("content-type", "image/webp"),
            ("cache-control", cache_control),
            ("x-content-type-options", "nosniff"),
        ])
        .into_response())
}

async fn authorize_order_photo(auth: &Auth<User>, key: &str, token: Option<&str>) -> laravel::Result<bool> {
    let Some(photo) = OrderPhoto::first_where(OrderPhoto::path.eq(key)).await? else {
        return Ok(false);
    };

    if let Some(tok) = token
        && is_valid_track_token(tok)
    {
        let order = Order::query()
            .filter(Order::id.eq(photo.order_id) & Order::track_token.eq(tok))
            .first()
            .await?;
        if let Some(order) = order {
            if let Site::Shop { slug } = current_site() {
                let shop = Shop::find(order.shop_id).await?;
                if shop.is_some_and(|s| s.slug == slug && !s.is_suspended()) {
                    return Ok(true);
                }
            } else {
                return Ok(true);
            }
        }
    }

    if let Some(user) = auth.user().await?
        && let Some((shop, member)) = ShopMember::find_active_for_user(user.id, photo.shop_id).await?
        && !shop.is_suspended()
        && (member.role == ShopRole::Owner || shop.is_pro())
    {
        return Ok(true);
    }

    Ok(false)
}

async fn authorize_private_shop_file(auth: &Auth<User>, kind: UploadKind, key: &str) -> laravel::Result<bool> {
    let Some(user) = auth.user().await? else {
        return Ok(false);
    };

    if kind == UploadKind::Proof {
        let Some(proof) = PaymentProof::first_where(PaymentProof::path.eq(key)).await? else {
            return Ok(false);
        };
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, proof.shop_id).await? else {
            return Ok(false);
        };
        if shop.is_suspended() || (member.role == ShopRole::Staf && !shop.is_pro()) {
            return Ok(false);
        }
        if member.role == ShopRole::Staf
            && let Some(branch_id) = member.branch_id
        {
            let order = Order::find(proof.order_id).await?;
            if order.is_none_or(|o| o.branch_id != branch_id) {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    // Billing proofs open for the super-admin and the owner of the invoice's shop.
    let Some(invoice) = SubscriptionPayment::first_where(SubscriptionPayment::proof_path.eq(key)).await? else {
        return Ok(false);
    };
    if user.is_admin && user.email_verified_at.is_some() {
        return Ok(true);
    }
    let member = ShopMember::find_active_for_user(user.id, invoice.shop_id).await?;
    Ok(member.is_some_and(|(shop, m)| m.role == ShopRole::Owner && !shop.is_suspended()))
}
