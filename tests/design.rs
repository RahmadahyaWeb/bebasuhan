use laravel::testing::prelude::*;

#[laravel::test]
async fn the_design_system_preview_renders_base_components(app: Application) {
    app.get("/_ui")
        .await
        .assert_ok()
        .assert_view_is("design.show")
        .assert_see("Bebasuhan UI Tokens")
        .assert_see("Pesan sekarang")
        .assert_see("Regular Clean")
        .assert_see("Menunggu konfirmasi")
        .assert_see("Perubahan toko berhasil disimpan.")
        .assert_see("Isi alamat email yang valid.")
        .assert_see_html("--brand: #16423c;");
}
