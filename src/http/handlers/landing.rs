use laravel::head::{self, Head, OgType};
use laravel::prelude::*;
use laravel::view::View;

use crate::actions::billing::{PRO_MONTHLY, PRO_YEARLY};

pub const TITLE: &str = "Bebasuhan · Satu link untuk toko cuci sepatu: order, lacak, dan bayar QRIS";
const DESCRIPTION: &str = "Pelanggan cek status sepatu dan bayar QRIS dari link yang dikirim lewat WA. Order online, label QR, pengingat ambil, dan laporan laba. Gratis untuk 30 order per bulan.";

pub async fn show() -> View {
    head::merge(
        Head::new()
            .exact_title(TITLE)
            .description(DESCRIPTION)
            .og_type(OgType::Website)
            .og_site_name("Bebasuhan"),
    );

    view(
        "landing.index",
        data! { pro_monthly => PRO_MONTHLY, pro_yearly => PRO_YEARLY },
    )
}
