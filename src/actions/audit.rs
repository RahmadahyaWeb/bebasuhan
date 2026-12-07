use laravel::model::create;

use crate::models::AuditLog;
use crate::support::tenant::ShopScope;

pub async fn record(
    scope: &ShopScope,
    action: &str,
    target_type: &str,
    target_id: impl ToString,
    meta: Option<serde_json::Value>,
) -> laravel::Result<AuditLog> {
    create!(AuditLog {
        shop_id: Some(scope.shop_id),
        actor_user_id: Some(scope.user_id),
        action: action.to_owned(),
        target_type: target_type.to_owned(),
        target_id: target_id.to_string(),
        meta,
        created_at: laravel::now(),
    })
    .await
}

pub async fn list_for_shop(scope: &ShopScope, limit: u64) -> laravel::Result<Vec<AuditLog>> {
    scope.require_owner()?;

    AuditLog::for_shop(scope)
        .with(AuditLog::actor)
        .order_by(AuditLog::created_at.desc())
        .order_by(AuditLog::id.desc())
        .limit(limit)
        .get()
        .await
}
