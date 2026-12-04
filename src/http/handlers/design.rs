use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    head::merge(Head::new().title("Sistem Desain"));

    view("design.show", ())
}
