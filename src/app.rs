use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgType, Robots, TwitterCard};
use laravel::http::{IntoResponse, Method, Redirect};
use laravel::{Application, model};

use crate::config::janjiyan::JanjiyanConfig;
use crate::http::middleware::site::resolve_site;
use crate::models::User;
use crate::routes;
use crate::support::tenant::TenantAccessError;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_middleware(|middleware, config| {
            let root_domain = config.section::<JanjiyanConfig>().root_domain.clone();
            middleware.trust_hosts([root_domain.clone(), format!("*.{root_domain}")]);
            // Caddy terminates TLS on the same VPS; without this every cross-subdomain link would be http://.
            middleware.trust_proxies(["127.0.0.1/32", "::1/128"]);
            middleware.web(|web| {
                web.append(resolve_site);
            });
        })
        .with_head(|head, config| {
            head.defaults(
                Head::new()
                    .title_template("%s · Bebasuhan")
                    .description("SaaS link toko untuk usaha cuci sepatu.")
                    .theme_color("#ffffff")
                    .canonical()
                    .og_type(OgType::Website)
                    .og_site_name(&config.app.name)
                    .twitter_card(TwitterCard::SummaryLargeImage),
            );
            head.errors(Head::new().robots(Robots::None));
            head.error(404, Head::new().title("Halaman tidak ditemukan"));
        })
        .with_views(|views, _| {
            views.minijinja(|env| {
                env.add_function("image_url", |key: String| crate::services::uploads::image_url(&key));
                env.add_filter("rupiah", |amount: i64| crate::support::format::rupiah(amount));
                env.add_filter("phone", |phone: String| crate::support::format::phone_display(&phone));
            });
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            errors.render(|error: &TenantAccessError, request, _status| {
                if request.wants_json()
                    || !matches!(*request.method(), Method::GET | Method::HEAD)
                    || matches!(request.path(), "/laporan/ekspor" | "/ulasan/qr")
                {
                    return None;
                }
                match error {
                    TenantAccessError::OwnerRequired => Some(Redirect::to("/").into_response()),
                    TenantAccessError::ShopSuspended => Some(Redirect::to("/ditangguhkan").into_response()),
                    TenantAccessError::StaffLocked => Some(Redirect::to("/staf-terkunci").into_response()),
                }
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
