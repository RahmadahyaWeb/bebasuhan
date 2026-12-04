use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    view("welcome", data! { laravel_version => laravel::VERSION })
}
