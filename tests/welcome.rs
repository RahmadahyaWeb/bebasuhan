use laravel::testing::prelude::*;

#[laravel::test]
async fn the_landing_and_login_pages_render(app: Application) {
    app.get("http://www.localhost:8000/").await.assert_ok();
    app.get("http://localhost:8000/masuk").await.assert_ok();
}
