pub mod activity;
pub mod admin;
pub mod auth;
pub mod billing;
pub mod branches;
pub mod campaign_queue;
pub mod campaigns;
pub mod capital;
pub mod customer_stamps;
pub mod customers;
pub mod dashboard;
pub mod design;
pub mod expenses;
pub mod files;
pub mod gallery;
pub mod invitations;
pub mod invoice_proofs;
pub mod invoices;
pub mod labels;
pub mod landing;
pub mod loyalty;
pub mod order_photos;
pub mod orders;
pub mod passwords;
pub mod payments;
pub mod pricing;
pub mod privacy;
pub mod profile;
pub mod public_orders;
pub mod report_exports;
pub mod reports;
pub mod review_qr;
pub mod reviews;
pub mod root;
pub mod scan;
pub mod services;
pub mod session_hint;
pub mod settings;
pub mod shop;
pub mod shop_branches;
pub mod shop_photos;
pub mod social;
pub mod staff;
pub mod stages;
pub mod standee_requests;
pub mod verification;
pub mod vouchers;
pub mod wa_templates;
pub mod warranty_claims;
pub mod webhooks;
pub mod welcome;
pub mod wizard;
pub mod zones;

/// A 404 rendered with one of the Next app's scoped not-found pages (`errors/404.html` variants).
pub fn not_found_page(variant: &str, title: &str) -> laravel::view::View {
    use laravel::head::{self, Head, Robots};
    use laravel::prelude::*;

    head::merge(Head::new().title(title).robots(Robots::None));
    view("errors.404", data! { status => 404, message => "Not Found", variant }).with_status(404)
}
