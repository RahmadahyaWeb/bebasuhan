use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;

use crate::config::janjiyan::JanjiyanConfig;
use crate::models::User;
use crate::support::host::landing_origin;

/// Read-only hint so the landing site can swap "Masuk" for "Buka dashboard" without sharing the
/// session cookie across subdomains. Only landing origins may read it with credentials.
pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let signed_in = auth.user().await?.is_some_and(|u| u.email_verified_at.is_some());
    let mut response = Json(json!({ "signedIn": signed_in }))
        .into_response()
        .with_headers([("cache-control", "no-store"), ("vary", "Origin, Cookie")]);

    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let mut allowed = vec![format!("https://{root_domain}"), format!("https://www.{root_domain}")];
    if !config.app.env.is_production() {
        allowed.push(landing_origin(&request.origin(), root_domain));
    }
    let origin = request.header("origin").map(str::to_owned);
    if let Some(origin) = origin.filter(|o| allowed.contains(o)) {
        response = response.with_headers([
            ("access-control-allow-origin", origin.as_str()),
            ("access-control-allow-credentials", "true"),
        ]);
    }
    Ok(response)
}
