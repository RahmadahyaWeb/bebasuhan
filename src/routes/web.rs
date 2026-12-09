use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    activity, admin, auth, billing, branches, campaign_queue, campaigns, capital, customer_stamps, customers,
    dashboard, design, expenses, files, gallery, invitations, invoice_proofs, invoices, labels, loyalty, order_photos,
    orders, passwords, payments, pricing, privacy, profile, public_orders, report_exports, reports, review_qr, reviews,
    root, scan, services, session_hint, settings, shop, shop_branches, shop_photos, social, staff, stages,
    standee_requests, verification, vouchers, wa_templates, warranty_claims, wizard, zones,
};
use crate::http::middleware::admin::admin_only;
use crate::http::middleware::owner::owner_only;
use crate::http::middleware::site::{ensure_auth_site, ensure_site};
use crate::support::host::SiteKind;

pub fn routes(route: &mut Router) {
    route.get("/", root::show);
    route.get("/_ui", design::show);
    route.get("/files/{kind}/{name}", files::show);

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

            route.get("/staf-terkunci", staff::locked);
            route.get("/ditangguhkan", dashboard::suspended);
            route.post("/undangan/{token}", invitations::accept);

            route.get("/branches", branches::index);
            route.get("/branches/{branch}", branches::show);
            route.patch("/branches/{branch}", branches::update);
        });

    route.middleware(ensure_site(SiteKind::App)).group(|route| {
        route.get("/undangan/{token}", invitations::show);
        route.get("/session-hint", session_hint::show);
    });

    route.middleware(ensure_site(SiteKind::Landing)).group(|route| {
        route.get("/harga", pricing::show);
        route.get("/privasi", privacy::show);
    });

    route
        .middleware((ensure_site(SiteKind::App), Authenticate, RequireVerifiedEmail))
        .group(|route| {
            route.get("/mulai", wizard::step1);
            route.post("/mulai", wizard::store_step1);

            route.middleware(owner_only).group(|route| {
                route.get("/mulai/jam", wizard::step2);
                route.post("/mulai/jam", wizard::store_step2);
                route.get("/mulai/layanan", wizard::step3);
                route.post("/mulai/layanan", wizard::store_step3);
                route.get("/mulai/qris", wizard::step4);
                route.post("/mulai/qris", wizard::store_step4);
                route.get("/mulai/maps", wizard::step5);
                route.post("/mulai/maps", wizard::store_step5);
                route.get("/mulai/wa", wizard::step6);

                route.get("/layanan", services::index);
                route.get("/layanan/baru", services::create_form);
                route.post("/layanan", services::store);
                route.get("/layanan/{id}", services::edit);
                route.post("/layanan/{id}", services::update_service);
                route.post("/layanan/{id}/hapus", services::destroy);
                route.post("/layanan/{id}/urutan", services::reorder);

                route.get("/galeri", gallery::index);
                route.get("/galeri/baru", gallery::create_form);
                route.post("/galeri", gallery::store);
                route.get("/galeri/{id}", gallery::edit);
                route.post("/galeri/{id}", gallery::update_item);
                route.post("/galeri/{id}/hapus", gallery::destroy);
                route.post("/galeri/{id}/urutan", gallery::reorder);

                route.get("/foto-toko", shop_photos::index);
                route.get("/foto-toko/baru", shop_photos::create_form);
                route.post("/foto-toko", shop_photos::store);
                route.get("/foto-toko/{id}", shop_photos::edit);
                route.post("/foto-toko/{id}", shop_photos::update_photo);
                route.post("/foto-toko/{id}/hapus", shop_photos::destroy);
                route.post("/foto-toko/{id}/urutan", shop_photos::reorder);

                route.get("/profil", profile::edit);
                route.post("/profil", profile::update_profile);

                route.get("/zona", zones::index);
                route.get("/zona/baru", zones::create_form);
                route.post("/zona", zones::store);
                route.get("/zona/{id}", zones::edit);
                route.post("/zona/{id}", zones::update_zone);
                route.post("/zona/{id}/hapus", zones::destroy);
                route.post("/zona/{id}/urutan", zones::reorder);

                route.get("/tahap", stages::edit);
                route.post("/tahap", stages::update_stages);

                route.get("/pengaturan", settings::index);
                route.get("/template-wa", wa_templates::edit);
                route.post("/template-wa", wa_templates::update);

                route.get("/staf", staff::index);
                route.post("/staf", staff::store);
                route.post("/staf/undangan/{id}/hapus", staff::destroy_invitation);
                route.post("/staf/{id}", staff::update_member);
                route.post("/staf/{id}/hapus", staff::destroy_member);
                route.get("/riwayat", activity::index);
                route.get("/cabang", shop_branches::index);
                route.post("/cabang", shop_branches::store);
                route.post("/cabang/{id}", shop_branches::update);
                route.post("/cabang/{id}/hapus", shop_branches::destroy);

                route.post("/pelanggan/{id}/hapus", customers::destroy);

                route.get("/voucher", vouchers::index);
                route.post("/voucher", vouchers::store);
                route.post("/voucher/{id}/aktif", vouchers::update_active);
                route.post("/voucher/{id}/hapus", vouchers::destroy);

                route.post("/kampanye", campaigns::store);
                route.post("/kampanye/otomatis", campaigns::update_auto);

                route.get("/loyalti", loyalty::edit);
                route.post("/loyalti", loyalty::update);
                route.post("/loyalti/pratinjau", loyalty::preview);

                route.get("/ulasan", reviews::index);
                route.get("/ulasan/qr", review_qr::show);
                route.get("/ulasan/standee", standee_requests::index);
                route
                    .post("/ulasan/standee", standee_requests::store)
                    .middleware(Throttle::per_minute(10).bucket("standee-request"));
                route.post("/ulasan/{id}/tampil", reviews::update_visibility);

                route.get("/pengeluaran", expenses::index);
                route.post("/pengeluaran", expenses::store);
                route.post("/pengeluaran/{id}", expenses::update);
                route.post("/pengeluaran/{id}/hapus", expenses::destroy);

                route.get("/modal", capital::index);
                route.post("/modal", capital::store);
                route.post("/modal/{id}", capital::update);
                route.post("/modal/{id}/hapus", capital::destroy);

                route.get("/laporan", reports::index);
                route.get("/laporan/ekspor", report_exports::show);

                route.get("/langganan", billing::show);
                route.post("/langganan/tagihan", invoices::store);
                route.post("/langganan/tagihan/{id}/bukti", invoice_proofs::store);
            });

            route.get("/pelanggan", customers::index);
            route.get("/pelanggan/{id}", customers::show);
            route.post("/pelanggan/{id}", customers::update);
            route.post("/pelanggan/{id}/stempel/hapus", customer_stamps::destroy);
            route.get("/kampanye", campaigns::index);
            route.get("/kampanye/{id}", campaigns::show);
            route.post("/kampanye/antrian/{id}", campaign_queue::update);

            route.get("/customers/lookup", orders::lookup_customer);

            route.get("/order", orders::index);
            route.get("/order/masuk", orders::incoming);
            route.get("/order/selesai", orders::closed);
            route.get("/order/baru", orders::create_form);
            route.post("/order/baru", orders::store);
            route.post("/order/voucher", orders::preview_voucher);
            route.post("/order/status-bulk", orders::bulk_status);
            route.get("/order/{id}", orders::show);
            route.get("/order/{id}/nota", orders::nota);
            route.post("/order/{id}/terima", orders::accept);
            route.post("/order/{id}/tolak", orders::reject);
            route.post("/order/{id}/status", orders::update_status);
            route.post("/order/{id}/foto", orders::store_photo);
            route.get("/order/{id}/foto", order_photos::index);
            route.post("/order/{id}/foto/{photo}/bagikan", order_photos::update_share);
            route.post("/order/{id}/foto/{photo}/hapus", order_photos::destroy);
            route.get("/order/{id}/label", labels::show);
            route.get("/order/{id}/label.pdf", labels::pdf);
            route.get("/scan", scan::index);
            route.get("/garansi", warranty_claims::index);
            route.post("/cabang/aktif", shop_branches::switch);

            route.get("/pembayaran", payments::index);
            route.post("/pembayaran/{id}/lunas", payments::confirm_proof);
            route.post("/pembayaran/{id}/tolak", payments::reject_proof);
            route.post("/pembayaran/{id}/tunai", payments::confirm_cash);
        });

    route
        .middleware((ensure_site(SiteKind::Admin), Authenticate, admin_only))
        .group(|route| {
            route.get("/toko/{id}", admin::shops::show);
            route.post("/toko/{id}/paket", admin::shop_plans::update);
            route.post("/toko/{id}/tangguhkan", admin::shop_suspensions::store);
            route.post("/toko/{id}/aktifkan", admin::shop_suspensions::destroy);
            route.get("/tagihan", admin::invoices::index);
            route.post("/tagihan/{id}/aktifkan", admin::invoice_activations::store);
            route.post("/tagihan/{id}/tolak", admin::invoice_rejections::store);
            route.get("/standee", admin::standees::index);
            route.post("/standee/{id}", admin::standees::update);
            route.get("/wa", admin::wa::index);
            route.post("/wa/nomor", admin::wa_slots::update);
            route.post("/wa/batas", admin::wa_limits::update);
            route.post("/wa/template", admin::wa_templates::update);
            route.get("/audit", admin::audit::index);
        });

    route.middleware(ensure_site(SiteKind::Shop)).group(|route| {
        route.get("/pesan", public_orders::create_form);
        route
            .post("/pesan", public_orders::store)
            .middleware(Throttle::per_minute(30).bucket("online-order"));
        route
            .post("/pesan/voucher", public_orders::preview_voucher)
            .middleware(Throttle::per_minute(30).bucket("online-order-voucher"));
        route.get("/t/{token}", shop::track);
        route.get("/r/{token}", shop::review_link);
        route.get("/t/{token}/nota", shop::nota);
        route
            .post("/t/{token}/bukti", shop::store_proof)
            .middleware(Throttle::per_minute(10).bucket("payment-proof"));
        route.post("/t/{token}/ulasan", shop::store_review);
        route
            .post("/t/{token}/garansi", shop::store_warranty)
            .middleware(Throttle::per_minute(15).bucket("warranty-claim"));
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
