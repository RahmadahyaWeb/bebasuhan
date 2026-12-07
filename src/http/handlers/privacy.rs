use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    head::merge(Head::new().exact_title("Kebijakan Privasi · Bebasuhan").description(
        "Data apa yang dikumpulkan Bebasuhan, untuk apa, siapa yang bisa melihatnya, dan cara meminta data dihapus (UU PDP Nomor 27 Tahun 2022).",
    ));

    view("landing.privasi", ())
}
