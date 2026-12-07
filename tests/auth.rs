use app::models::User;
use app::seeders;
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_register_and_verify_their_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let response = app
        .post("/daftar")
        .from("/daftar")
        .form([
            ("name", "Raka Pratama"),
            ("email", "Raka@Soklenn.test"),
            ("password", "secret1234"),
            ("password_confirmation", "secret1234"),
        ])
        .await;

    response.assert_redirect_to("/verifikasi-email");

    app.assert_database_has("users", json!({ "name": "Raka Pratama", "email": "raka@soklenn.test" }))
        .await;

    let emails = mail.queued::<VerificationEmail>();
    assert_eq!(emails.len(), 1);
    let verify_url = emails[0].mailable().url.clone();

    // Unverified user is redirected to verification notice when visiting /
    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/verifikasi-email");

    // Visiting signed verification link marks email verified and redirects home
    app.get(&verify_url)
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/");

    let user = User::first_where(User::email.eq("raka@soklenn.test"))
        .await?
        .expect("registered user should exist");
    assert!(user.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn users_can_login_logout_and_hit_login_rate_limit(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "owner@example.com",
        password: "secret1234",
    })
    .await?;

    // Wrong password increments throttle up to 5 attempts, 6th returns 429
    for _ in 0..5 {
        app.post("/masuk")
            .from("/masuk")
            .form([("email", "owner@example.com"), ("password", "wrong-pass")])
            .await
            .assert_redirect_back_with_errors(&["email"])
            .assert_guest();
    }

    app.post("/masuk")
        .from("/masuk")
        .form([("email", "owner@example.com"), ("password", "wrong-pass")])
        .await
        .assert_too_many_requests();

    app.travel(2.minutes());

    let login_res = app
        .post("/masuk")
        .from("/masuk")
        .form([
            ("email", "owner@example.com"),
            ("password", "secret1234"),
            ("remember", "1"),
        ])
        .await;

    login_res.assert_redirect_to("/").assert_authenticated_as(&user);

    app.get("/")
        .with_cookies_from(&login_res)
        .await
        .assert_redirect_to("/mulai");

    let logout_res = app.post("/keluar").with_cookies_from(&login_res).await;

    logout_res.assert_redirect_to("/masuk").assert_guest();

    app.get("/")
        .with_cookies_from(&logout_res)
        .await
        .assert_redirect_to("/masuk");

    Ok(())
}

#[laravel::test]
async fn users_can_request_and_complete_password_reset(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() {
        email: "reset@example.com",
        password: "old-password1",
    })
    .await?;

    app.post("/lupa-password")
        .from("/lupa-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_back()
        .assert_session_present("status");

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_see("Simpan password baru");

    app.post("/reset-password")
        .from(&format!("/reset-password/{token}?email={}", user.email))
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password123"),
            ("password_confirmation", "new-password123"),
        ])
        .await
        .assert_redirect_to("/masuk");

    // Old password rejected, new password accepted
    app.post("/masuk")
        .from("/masuk")
        .form([("email", user.email.as_str()), ("password", "old-password1")])
        .await
        .assert_guest();

    app.post("/masuk")
        .from("/masuk")
        .form([("email", user.email.as_str()), ("password", "new-password123")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn password_reset_verifies_an_unverified_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified().admin() {
        email: "migrated-admin@example.com",
        password: None,
    })
    .await?;

    app.post("/lupa-password")
        .from("/lupa-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_back();
    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.post("/reset-password")
        .from(&format!("/reset-password/{token}?email={}", user.email))
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password123"),
            ("password_confirmation", "new-password123"),
        ])
        .await
        .assert_redirect_to("/masuk");

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn invalid_reset_token_leaves_email_unverified(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() {
        email: "unverified@example.com",
    })
    .await?;

    app.post("/reset-password")
        .from(&format!("/reset-password/wrong?email={}", user.email))
        .form([
            ("token", "wrong"),
            ("email", user.email.as_str()),
            ("password", "new-password123"),
            ("password_confirmation", "new-password123"),
        ])
        .await
        .assert_redirect_back();

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_none());

    Ok(())
}

#[laravel::test]
async fn auth_routes_are_not_exposed_on_shop_or_landing_hosts(app: Application) -> laravel::Result<()> {
    app.seed(seeders::soklenn).await;

    app.get("http://soklenn.localhost:8000/masuk").await.assert_not_found();
    app.get("http://soklenn.localhost:8000/daftar").await.assert_not_found();
    app.get("http://www.localhost:8000/masuk").await.assert_not_found();
    app.get("http://admin.localhost:8000/daftar").await.assert_not_found();

    Ok(())
}
