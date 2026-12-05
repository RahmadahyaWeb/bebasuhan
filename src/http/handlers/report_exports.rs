use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::prelude::*;

use crate::actions::expenses::Period;
use crate::actions::exports::{self, ExportType};
use crate::models::User;
use crate::support::format::{add_days, today_in};
use crate::support::tenant::ShopScope;

#[laravel::query]
pub struct ExportQuery {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// `.xlsx` download for the report page; `to` is inclusive, capped at 366 days. Owner + Pro; follows the active branch.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ExportQuery>,
    session: Session,
) -> laravel::Result<Response> {
    let scope = ShopScope::resolve_owner(&user, &session).await?;
    let Some(kind) = query.kind.as_deref().and_then(ExportType::parse) else {
        return Ok((StatusCode::BAD_REQUEST, "Jenis ekspor tidak dikenal.").into_response());
    };
    let today = today_in(&scope.shop.timezone);
    let parse = |raw: &Option<String>| {
        raw.as_deref()
            .filter(|s| s.len() == 10)
            .and_then(|s| s.parse::<laravel::time::civil::Date>().ok())
    };
    let (from, to) = match (parse(&query.from), parse(&query.to)) {
        (Some(f), Some(t)) if f <= t => (f, add_days(t, 1).min(add_days(f, 366))),
        _ => crate::actions::expenses::month_range(&today.to_string()[..7]).unwrap_or((today, add_days(today, 1))),
    };
    let (bytes, filename) = exports::build(
        &scope,
        kind,
        Period {
            from,
            to,
            branch_id: scope.active_branch_id,
        },
    )
    .await?;
    let disposition = format!("attachment; filename=\"{filename}\"");
    Ok(bytes
        .with_headers([
            (
                "content-type",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ),
            ("content-disposition", disposition.as_str()),
            ("cache-control", "private, no-store"),
        ])
        .into_response())
}
