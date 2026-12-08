use app::mail::StaffInvitationMail;
use app::models::{AuditLog, Branch, Plan, Shop, ShopMember, ShopRole, StaffInvitation, User};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const HOST: &str = "app.localhost:8000";

struct Fixture {
    shop: Shop,
    owner: User,
    staff: User,
    branch: Branch,
}

async fn fixture(slug: &str, plan: Plan) -> laravel::Result<Fixture> {
    let owner = User::factory().create().await?;
    let staff = User::factory().create().await?;
    let shop = create!(Shop {
        slug,
        name: "Staf Clean",
        accent_color: "#141414",
        timezone: "Asia/Jakarta",
        order_prefix: "STF",
        plan,
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &owner,
        role: ShopRole::Owner
    })
    .await?;
    create!(ShopMember {
        shop: &shop,
        user: &staff,
        role: ShopRole::Staf
    })
    .await?;
    let branch = create!(Branch {
        shop: &shop,
        name: "Pusat"
    })
    .await?;
    Ok(Fixture {
        shop,
        owner,
        staff,
        branch,
    })
}

#[laravel::test]
async fn staff_redirects_home_on_every_owner_route(app: Application) -> laravel::Result<()> {
    let f = fixture("staf-forbidden", Plan::Pro).await?;
    for path in [
        "/profil",
        "/layanan",
        "/layanan/baru",
        "/galeri",
        "/foto-toko",
        "/zona",
        "/tahap",
        "/mulai/jam",
        "/mulai/qris",
        "/pengaturan",
        "/template-wa",
        "/staf",
        "/riwayat",
    ] {
        app.get(path)
            .header("host", HOST)
            .acting_as(&f.staff)
            .await
            .assert_redirect_to("/");
    }
    for path in ["/profil", "/template-wa", "/staf"] {
        app.post(path)
            .header("host", HOST)
            .acting_as(&f.staff)
            .form([("email", "x@y.id")])
            .await
            .assert_status(403);
    }

    // Revenue never reaches staff; operational pages stay open.
    app.get("/")
        .header("host", HOST)
        .acting_as(&f.staff)
        .await
        .assert_ok()
        .assert_dont_see("Omzet");
    app.get("/order")
        .header("host", HOST)
        .acting_as(&f.staff)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn owner_invites_staff_by_email_and_invite_is_single_use(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let f = fixture("staf-invite", Plan::Pro).await?;

    app.post("/staf")
        .header("host", HOST)
        .acting_as(&f.owner)
        .form([("email", "Rina@Contoh.id"), ("branch_id", &f.branch.id.to_string())])
        .await
        .assert_redirect_to("/staf");

    mail.assert_sent_times::<StaffInvitationMail>(1);
    mail.assert_sent_where::<StaffInvitationMail>(|sent| {
        sent.has_to("rina@contoh.id") && sent.mailable().invite_url.contains("/undangan/")
    });
    let invite = StaffInvitation::query()
        .filter(StaffInvitation::shop_id.eq(f.shop.id))
        .first_or_fail()
        .await?;
    assert_eq!(invite.email, "rina@contoh.id");
    assert_eq!(invite.branch_id, Some(f.branch.id));

    // Guest sees the invite and is told to sign in.
    app.get(format!("/undangan/{}", invite.token))
        .header("host", HOST)
        .await
        .assert_ok()
        .assert_see("Staf Clean");

    // Wrong account is refused.
    let stranger = User::factory().create().await?;
    app.post(format!("/undangan/{}", invite.token))
        .header("host", HOST)
        .acting_as(&stranger)
        .await
        .assert_redirect_to(format!("/undangan/{}", invite.token));
    assert!(
        ShopMember::query()
            .filter(ShopMember::user_id.eq(stranger.id))
            .first()
            .await?
            .is_none()
    );

    let mut rina = User::factory().create().await?;
    update!(rina {
        email: "rina@contoh.id"
    })
    .await?;
    app.post(format!("/undangan/{}", invite.token))
        .header("host", HOST)
        .acting_as(&rina)
        .await
        .assert_redirect_to("/");
    let member = ShopMember::query()
        .filter(ShopMember::shop_id.eq(f.shop.id) & ShopMember::user_id.eq(rina.id))
        .first_or_fail()
        .await?;
    assert_eq!(member.role, ShopRole::Staf);
    assert_eq!(member.branch_id, Some(f.branch.id));

    // Second use is rejected.
    app.get(format!("/undangan/{}", invite.token))
        .header("host", HOST)
        .acting_as(&rina)
        .await
        .assert_ok()
        .assert_see("sudah");
    assert!(
        AuditLog::query()
            .filter(AuditLog::action.eq("staff.accept_invite"))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn expired_invite_and_free_plan_are_rejected(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let f = fixture("staf-expired", Plan::Pro).await?;
    app.post("/staf")
        .header("host", HOST)
        .acting_as(&f.owner)
        .form([("email", "late@contoh.id")])
        .await;
    let invite = StaffInvitation::query()
        .filter(StaffInvitation::shop_id.eq(f.shop.id))
        .first_or_fail()
        .await?;

    app.travel(8.days());
    let mut late = User::factory().create().await?;
    update!(late {
        email: "late@contoh.id"
    })
    .await?;
    app.post(format!("/undangan/{}", invite.token))
        .header("host", HOST)
        .acting_as(&late)
        .await;
    assert!(
        ShopMember::query()
            .filter(ShopMember::user_id.eq(late.id))
            .first()
            .await?
            .is_none()
    );

    let free = fixture("staf-free", Plan::Gratis).await?;
    app.post("/staf")
        .header("host", HOST)
        .acting_as(&free.owner)
        .form([("email", "a@contoh.id")])
        .await
        .assert_redirect();
    assert!(
        StaffInvitation::query()
            .filter(StaffInvitation::shop_id.eq(free.shop.id))
            .first()
            .await?
            .is_none()
    );
    mail.assert_sent_times::<StaffInvitationMail>(1);
    Ok(())
}

#[laravel::test]
async fn staff_of_downgraded_shop_lands_on_locked_page(app: Application) -> laravel::Result<()> {
    let f = fixture("staf-locked", Plan::Gratis).await?;
    app.get("/")
        .header("host", HOST)
        .acting_as(&f.staff)
        .await
        .assert_redirect_to("/staf-terkunci");
    app.get("/staf-terkunci")
        .header("host", HOST)
        .acting_as(&f.staff)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn activity_feed_is_pro_owner_only_and_lists_audits(app: Application) -> laravel::Result<()> {
    let f = fixture("staf-riwayat", Plan::Pro).await?;
    app.post("/zona")
        .header("host", HOST)
        .acting_as(&f.owner)
        .form([("name", "Kota Riwayat"), ("fee", "10000"), ("active", "on")])
        .await;
    app.get("/riwayat")
        .header("host", HOST)
        .acting_as(&f.owner)
        .await
        .assert_ok()
        .assert_see("Kota Riwayat");

    let free = fixture("staf-riwayat-free", Plan::Gratis).await?;
    app.get("/riwayat")
        .header("host", HOST)
        .acting_as(&free.owner)
        .await
        .assert_ok()
        .assert_see("Pro");
    let _ = f.shop.id;
    Ok(())
}

#[laravel::test]
async fn settings_hub_and_manual_wa_templates_save_and_reset(app: Application) -> laravel::Result<()> {
    use app::models::ShopWaTemplate;
    let f = fixture("tpl-wa", Plan::Pro).await?;
    app.get("/pengaturan")
        .header("host", HOST)
        .acting_as(&f.owner)
        .await
        .assert_ok()
        .assert_see("/template-wa");
    app.get("/template-wa")
        .header("host", HOST)
        .acting_as(&f.owner)
        .await
        .assert_ok()
        .assert_see("data-wa-template-editor");

    app.post("/template-wa")
        .header("host", HOST)
        .acting_as(&f.owner)
        .form([("tpl_selesai", "Halo {nama}, order {kode} beres. {link_lacak}")])
        .await
        .assert_redirect_to("/template-wa");
    let saved = ShopWaTemplate::query()
        .filter(ShopWaTemplate::shop_id.eq(f.shop.id) & ShopWaTemplate::template.is_not_null())
        .get()
        .await?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].event, "selesai");

    app.post("/template-wa")
        .header("host", HOST)
        .acting_as(&f.owner)
        .form([("tpl_selesai", "pendek")])
        .await
        .assert_redirect();
    let still = ShopWaTemplate::query()
        .filter(ShopWaTemplate::shop_id.eq(f.shop.id) & ShopWaTemplate::event.eq("selesai"))
        .first_or_fail()
        .await?;
    assert_eq!(
        still.template.as_deref(),
        Some("Halo {nama}, order {kode} beres. {link_lacak}")
    );
    assert!(
        AuditLog::query()
            .filter(AuditLog::action.eq("wa_template.update"))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn review_short_link_redirects_to_track_review_anchor(app: Application) -> laravel::Result<()> {
    let f = fixture("review-link", Plan::Gratis).await?;
    app.get("/r/abcTOKEN123")
        .header("host", format!("{}.localhost:8000", f.shop.slug))
        .await
        .assert_redirect_to("/t/abcTOKEN123#ulasan");
    Ok(())
}
