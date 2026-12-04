use laravel::context;
use laravel::http::{Next, Request, Response, middleware};
use laravel::view;

use crate::config::janjiyan::JanjiyanConfig;
use crate::support::host::{Site, SiteKind, admin_origin, app_origin, landing_origin, site_from_host};

const SITE_CONTEXT_KEY: &str = "janjiyan_site";

pub fn current_site() -> Site {
    context::get_hidden::<Site>(SITE_CONTEXT_KEY).unwrap_or(Site::None)
}

#[middleware]
pub async fn resolve_site(request: Request, next: Next) -> laravel::Result<Response> {
    let config = laravel::config();
    let root_domain = &config.section::<JanjiyanConfig>().root_domain;
    let dev_localhost_is_app = !config.app.env.is_production();

    let host_header = request
        .header("host")
        .map(str::to_owned)
        .unwrap_or_else(|| request.host());
    let site = site_from_host(Some(&host_header), root_domain, dev_localhost_is_app);

    if site == Site::None {
        return Err(laravel::abort(404));
    }

    let origin = request.origin();
    view::share("landing_origin", landing_origin(&origin, root_domain));
    view::share("app_origin", app_origin(&origin, root_domain));
    view::share("admin_origin", admin_origin(&origin, root_domain));
    view::share("root_domain", root_domain.clone());
    view::share("site_kind", site.kind());

    context::add_hidden(SITE_CONTEXT_KEY, site);

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_site(request: Request, next: Next, required: SiteKind) -> laravel::Result<Response> {
    if current_site().kind() != Some(required) {
        return Err(laravel::abort(404));
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_auth_site(request: Request, next: Next) -> laravel::Result<Response> {
    if !matches!(current_site().kind(), Some(SiteKind::App | SiteKind::Admin)) {
        return Err(laravel::abort(404));
    }

    Ok(next.run(request).await)
}
