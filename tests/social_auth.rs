use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn new_user_can_sign_up_with_google(app: Application) -> laravel::Result<()> {
    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-123")
            .name("Owner Soklenn")
            .verified_email("Owner@Soklenn.test"),
    );

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    let res = app.get("/auth/google/callback").await;
    res.assert_redirect_to("/");

    app.get("/").with_cookies_from(&res).await.assert_redirect_to("/mulai");

    let user = User::first_where(User::email.eq("owner@soklenn.test"))
        .await?
        .expect("google user should be persisted");
    assert_eq!(user.provider, Some(Provider::GOOGLE));
    assert_eq!(user.provider_id.as_deref(), Some("google-123"));
    assert!(user.email_verified_at.is_some());
    assert!(user.password.is_none());

    Ok(())
}

#[laravel::test]
async fn google_login_links_existing_verified_account_and_clears_unverified_password(
    app: Application,
) -> laravel::Result<()> {
    let verified = create!(User::factory() {
        email: "verified@example.com",
        password: "secret-password",
    })
    .await?;

    let unverified = create!(User::factory().unverified() {
        email: "unverified@example.com",
        password: "squatter-password",
    })
    .await?;

    // 1. Verified email user keeps password and gets linked
    let _social1 = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("g-verified").verified_email("verified@example.com"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&verified);

    let reloaded_verified = User::find_or_fail(verified.id).await?;
    assert_eq!(reloaded_verified.provider, Some(Provider::GOOGLE));
    assert_eq!(reloaded_verified.provider_id.as_deref(), Some("g-verified"));
    assert!(reloaded_verified.password.is_some());

    // 2. Unverified email user has squatter password cleared and email marked verified
    let _social2 = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("g-unverified").verified_email("unverified@example.com"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&unverified);

    let reloaded_unverified = User::find_or_fail(unverified.id).await?;
    assert_eq!(reloaded_unverified.provider, Some(Provider::GOOGLE));
    assert_eq!(reloaded_unverified.provider_id.as_deref(), Some("g-unverified"));
    assert!(reloaded_unverified.email_verified_at.is_some());
    assert!(reloaded_unverified.password.is_none());

    Ok(())
}

#[laravel::test]
async fn google_login_rejects_unverified_email_and_handles_cancel(app: Application) -> laravel::Result<()> {
    let _social_unverified = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("g-nope").unverified_email("nope@example.com"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/masuk")
        .assert_guest();

    app.assert_database_missing("users", json!({ "email": "nope@example.com" }))
        .await;

    let _social_denied = social::fake().denied(Provider::GOOGLE);

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/masuk")
        .assert_guest();

    Ok(())
}
