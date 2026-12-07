use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::actions::billing;
use crate::config::janjiyan::JanjiyanConfig;
use crate::http::handlers::shop::PaymentProofForm;
use crate::models::User;
use crate::services::uploads::{self, UploadKind};
use crate::support::host::admin_origin;
use crate::support::tenant::ShopScope;

/// Owner's proof of payment for a Pro invoice; the super-admin is told by WA and email.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    input: ValidRequest<PaymentProofForm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let scope = ShopScope::resolve_owner(&user, request.session()?).await?;
    // Each upload emails and WAs the super-admin.
    if rate_limit::attempt(&format!("invoice-proof:{}", scope.shop_id), Limit::per(5, 10.minutes()))
        .await?
        .is_err()
    {
        invalid!(proof => "Terlalu banyak percobaan upload bukti. Tunggu sebentar lalu coba lagi.");
    }

    let key = match uploads::save_uploaded_file(UploadKind::Billing, &form.proof).await? {
        Ok(key) => key,
        Err(err) => invalid!(proof => err.to_string()),
    };
    let config = laravel::config();
    let admin_url = admin_origin(&request.origin(), &config.section::<JanjiyanConfig>().root_domain);
    match billing::upload_invoice_proof(&scope, id, &key, &admin_url).await? {
        Some(Ok(())) => Ok(Redirect::to("/langganan").with(
            "status",
            "Bukti bayar terkirim. Bebasuhan sedang mencocokkan pembayaran kamu. Kabar Pro aktif dikirim ke WA pemilik toko.",
        )),
        outcome => {
            let _ = uploads::delete_image(Some(&key)).await;
            match outcome {
                Some(Err(msg)) => invalid!(proof => msg),
                _ => Err(laravel::abort(404)),
            }
        }
    }
}
