use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    head::merge(Head::new().exact_title("Kebijakan Privasi · Janjiyan").description(
        "Data apa yang dikumpulkan Janjiyan, untuk apa, siapa yang bisa melihatnya, dan cara meminta data dihapus (UU PDP Nomor 27 Tahun 2022).",
    ));

    view("landing.privasi", ())
}
