use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    head::merge(Head::new().exact_title("Janjiyan · Link Toko Cuci Sepatu"));

    view("landing.index", ())
}
