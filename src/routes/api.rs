use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.post("/webhooks/fonnte", webhooks::fonnte);

    route.fallback(async || laravel::abort(404));
}
