use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

use crate::actions::billing::{PRO_MONTHLY, PRO_YEARLY};
use crate::support::format::rupiah;

pub async fn show() -> View {
    head::merge(Head::new().exact_title("Harga · Bebasuhan").description(format!(
        "Gratis untuk 1 cabang dan 30 order per bulan. Pro {} per cabang per bulan atau {} per cabang per tahun.",
        rupiah(i64::from(PRO_MONTHLY)),
        rupiah(i64::from(PRO_YEARLY)),
    )));

    view(
        "landing.harga",
        data! { pro_monthly => PRO_MONTHLY, pro_yearly => PRO_YEARLY },
    )
}
