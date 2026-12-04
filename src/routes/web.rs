use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{auth, branches, design, passwords, root, shop, social, verification, wizard};
use crate::http::middleware::site::{ensure_auth_site, ensure_site};
use crate::support::host::SiteKind;

pub fn routes(route: &mut Router) {
    route.get("/", root::show);
    route.get("/_ui", design::show);

    route.middleware(ensure_auth_site).group(|route| {
        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/masuk", auth::show_login);
            route.post("/masuk", auth::login);

            route.get("/lupa-password", passwords::show_forgot);
            route
                .post("/lupa-password", passwords::send_reset_link)
                .middleware(Throttle::per_minute(6).bucket("password-reset"));
            route.get("/reset-password/{token}", passwords::show_reset);
            route.post("/reset-password", passwords::reset);
        });

        route.post("/keluar", auth::logout).middleware(Authenticate);
    });

    route
        .middleware((ensure_site(SiteKind::App), RedirectIfAuthenticated))
        .group(|route| {
            route.get("/daftar", auth::show_register);
            route.post("/daftar", auth::register);
            route.get("/auth/{provider}/redirect", social::redirect);
            route.get("/auth/{provider}/callback", social::callback);
        });

    route
        .middleware((ensure_site(SiteKind::App), Authenticate))
        .group(|route| {
            route.get("/verifikasi-email", verification::notice);
            route
                .post("/verifikasi-email", verification::resend)
                .middleware(Throttle::per_minute(6).bucket("verification-resend"));
            route
                .get("/verifikasi-email/{id}/{hash}", verification::verify)
                .middleware(Throttle::per_minute(6).bucket("verification-verify"));

            route.get("/branches", branches::index);
            route.get("/branches/{branch}", branches::show);
            route.patch("/branches/{branch}", branches::update);
        });

    route
        .middleware((ensure_site(SiteKind::App), Authenticate, RequireVerifiedEmail))
        .group(|route| {
            route.get("/mulai", wizard::step1);
            route.post("/mulai", wizard::store_step1);
            route.get("/mulai/jam", wizard::step2);
            route.post("/mulai/jam", wizard::store_step2);
            route.get("/mulai/layanan", wizard::step3);
            route.post("/mulai/layanan", wizard::store_step3);
            route.get("/mulai/qris", wizard::step4);
            route.post("/mulai/qris", wizard::store_step4);
            route.get("/mulai/maps", wizard::step5);
            route.post("/mulai/maps", wizard::store_step5);
            route.get("/mulai/wa", wizard::step6);
        });

    route.middleware(ensure_site(SiteKind::Shop)).group(|route| {
        route.get("/t/{token}", shop::track);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
