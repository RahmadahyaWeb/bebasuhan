use laravel::db;
use laravel::rate_limit::{self, Limit};

use crate::actions::wa::{self, EnqueueWaInput};
use crate::actions::wa_optins;
use crate::actions::wa_owner::{self, OwnerOptInOutcome};
use crate::actions::wa_webhook::{IncomingFonnteMessage, WebhookProcessOutcome};
use crate::models::{Branch, Customer, OpeningHours, Order, Plan, Shop, WaMessageKind, WaOptinStatus};
use crate::support::format::{format_date_short_id, rupiah};
use crate::support::order_status::{label_of, load_shop_stages};
use crate::support::wa_templates::{shop_catalog_url, shop_track_url, wa_me_link};

pub const CEK_PER_PHONE_PER_HOUR: u32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BotCommand {
    Daftar(String),
    Cek(String),
    Harga,
    Jam,
    Toko,
    Stop,
    Mulai,
    Help,
}

pub fn parse_bot_command(raw: &str) -> BotCommand {
    let trimmed = raw.trim();
    if let Some((head, rest)) = split_first_word(trimmed) {
        if head.eq_ignore_ascii_case("daftar") && !rest.is_empty() && !rest.contains(char::is_whitespace) {
            return BotCommand::Daftar(rest.to_owned());
        }
        if head.eq_ignore_ascii_case("cek") && !rest.is_empty() && !rest.contains(char::is_whitespace) {
            return BotCommand::Cek(rest.to_owned());
        }
    }

    match trimmed.to_ascii_lowercase().as_str() {
        "harga" => BotCommand::Harga,
        "jam" => BotCommand::Jam,
        "toko" => BotCommand::Toko,
        "stop" => BotCommand::Stop,
        "mulai" => BotCommand::Mulai,
        _ => BotCommand::Help,
    }
}

pub fn format_opening_hours_text(hours: Option<&OpeningHours>) -> String {
    let Some(h) = hours else {
        return "Jam buka belum diatur toko.".to_owned();
    };
    let rows = [
        ("Senin", &h.mon),
        ("Selasa", &h.tue),
        ("Rabu", &h.wed),
        ("Kamis", &h.thu),
        ("Jumat", &h.fri),
        ("Sabtu", &h.sat),
        ("Minggu", &h.sun),
    ];
    rows.into_iter()
        .map(|(label, day)| match day {
            Some(d) => format!("{label}: {}-{}", d.open, d.close),
            None => format!("{label}: Tutup"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

struct ShopContext {
    shop: Shop,
    branch: Branch,
}

async fn find_latest_shop_context(sender_phone: &str) -> laravel::Result<Option<ShopContext>> {
    let customer_ids: Vec<u64> = Customer::query()
        .filter(Customer::phone.eq(sender_phone))
        .pluck(Customer::id)
        .await?;

    if customer_ids.is_empty() {
        return Ok(None);
    }

    let Some(order) = Order::query()
        .with(Order::shop)
        .with(Order::branch)
        .filter(Order::customer_id.is_in(customer_ids))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(ShopContext {
        shop: (*order.shop).clone(),
        branch: (*order.branch).clone(),
    }))
}

fn build_help_message(ctx: Option<&ShopContext>) -> String {
    let mut lines = vec![
        "Perintah yang tersedia:".to_owned(),
        "- cek <kode order> : cek status sepatu".to_owned(),
        "- harga : link katalog dan harga".to_owned(),
        "- jam : jam buka dan alamat toko".to_owned(),
        "- toko : chat langsung ke toko".to_owned(),
        "- STOP / MULAI : hentikan atau aktifkan notif otomatis".to_owned(),
        "Bot ini tidak meneruskan chat bebas.".to_owned(),
    ];

    if let Some(c) = ctx {
        let contact = match c.branch.whatsapp.as_deref().filter(|s| !s.is_empty()) {
            Some(wa) => wa_me_link(wa, None),
            None => shop_catalog_url(&c.shop.slug),
        };
        lines.push(format!("Chat {}: {contact}", c.shop.name));
    }

    lines.join("\n")
}

async fn enqueue_bot_reply(
    shop_id: Option<u64>,
    order_id: Option<u64>,
    to_phone: &str,
    body: String,
) -> laravel::Result<()> {
    wa::enqueue(EnqueueWaInput {
        shop_id,
        order_id,
        to_phone: to_phone.to_owned(),
        body,
        kind: WaMessageKind::BotReply,
    })
    .await?;
    Ok(())
}

async fn handle_cek(sender_phone: &str, raw_code: &str) -> laravel::Result<WebhookProcessOutcome> {
    let rate_key = format!("wa-bot:cek:{sender_phone}");
    if rate_limit::attempt(&rate_key, Limit::per_hour(CEK_PER_PHONE_PER_HOUR))
        .await?
        .is_err()
    {
        enqueue_bot_reply(
            None,
            None,
            sender_phone,
            "Batas cek order (10 kali per jam) tercapai. Coba lagi nanti atau hubungi toko langsung.".to_owned(),
        )
        .await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some("cek_rate_limited".to_owned()),
        });
    }

    let code_upper = raw_code.trim().to_ascii_uppercase();
    let Some(order) = Order::query()
        .with(Order::shop)
        .with(Order::branch)
        .with(Order::customer)
        .filter(db::raw!("upper(code) = {code_upper}"))
        .first()
        .await?
    else {
        enqueue_bot_reply(
            None,
            None,
            sender_phone,
            format!("Order {code_upper} tidak ditemukan. Pastikan kode order sesuai dengan nota kamu."),
        )
        .await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some("cek_not_found".to_owned()),
        });
    };

    let stages = load_shop_stages(order.shop.id).await?;
    let stage_label = label_of(&stages, order.status);
    let is_owner_of_order = sender_phone == order.customer.phone;
    let shop_wa_line = match order.branch.whatsapp.as_deref().filter(|s| !s.is_empty()) {
        Some(wa) => format!("Chat toko: {}", wa_me_link(wa, None)),
        None => format!("Hubungi {} langsung untuk bantuan.", order.shop.name),
    };

    // Privacy rule (PRD C3, 4.5): non-matching phone NEVER gets customer name, address, amount, or track link.
    if !is_owner_of_order {
        let body = [
            format!("Status order {}: {stage_label}.", order.code),
            "Demi privasi, detail order hanya dikirim ke nomor WA yang dipakai saat memesan.".to_owned(),
            shop_wa_line,
        ]
        .join("\n");

        enqueue_bot_reply(Some(order.shop.id), Some(order.id), sender_phone, body).await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some("cek_other_phone".to_owned()),
        });
    }

    let track_url = shop_track_url(&order.shop.slug, &order.track_token);

    // Free plan shops do NOT opt-in customers into automatic WA notifications (PRD C1, C3).
    if order.shop.plan != Plan::Pro {
        let body = [
            format!("Order {} ({})", order.code, order.shop.name),
            format!("Status: {stage_label}"),
            format!("Link lacak: {track_url}"),
            shop_wa_line,
        ]
        .join("\n");

        enqueue_bot_reply(Some(order.shop.id), Some(order.id), sender_phone, body).await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some("cek_gratis_no_optin".to_owned()),
        });
    }

    wa_optins::upsert_customer_optin(order.shop.id, sender_phone, WaOptinStatus::Aktif, Some(order.id)).await?;

    let est_text = if let Some(d) = order.est_ready_date {
        format_date_short_id(d)
    } else if order.est_days > 0 {
        format!("{} hari setelah diterima", order.est_days)
    } else {
        "Menunggu konfirmasi toko".to_owned()
    };
    let pay_label = order.pay_status.label();

    let body = [
        format!("Order {} ({})", order.code, order.shop.name),
        format!("Status: {stage_label}"),
        format!("Estimasi selesai: {est_text}"),
        format!("Total: {} ({pay_label})", rupiah(i64::from(order.total))),
        format!("Lacak: {track_url}"),
        "Notif otomatis aktif. Balas STOP untuk berhenti.".to_owned(),
    ]
    .join("\n");

    enqueue_bot_reply(Some(order.shop.id), Some(order.id), sender_phone, body).await?;
    Ok(WebhookProcessOutcome {
        status: "processed",
        action: Some("cek_pro_optin".to_owned()),
    })
}

pub async fn route_incoming_message(msg: IncomingFonnteMessage) -> laravel::Result<WebhookProcessOutcome> {
    let cmd = parse_bot_command(&msg.message);

    match cmd {
        BotCommand::Daftar(code) => {
            let action = match wa_owner::handle_owner_opt_in(&msg.sender, &code).await? {
                OwnerOptInOutcome::Ok { .. } => "owner_optin_ok",
                OwnerOptInOutcome::NotFound => "owner_optin_not_found",
                OwnerOptInOutcome::Expired { .. } => "owner_optin_expired",
            };
            return Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some(action.to_owned()),
            });
        }
        BotCommand::Cek(code) => return handle_cek(&msg.sender, &code).await,
        BotCommand::Stop => {
            wa_optins::stop_customer_optins(&msg.sender).await?;
            enqueue_bot_reply(
                None,
                None,
                &msg.sender,
                "Notif otomatis WA dihentikan. Balas MULAI kapan saja untuk mengaktifkan lagi.".to_owned(),
            )
            .await?;
            return Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some("optin_stop".to_owned()),
            });
        }
        BotCommand::Mulai => {
            let (updated, shop_id) = wa_optins::resume_customer_optins(&msg.sender).await?;
            let body = if updated > 0 {
                "Notif otomatis WA aktif kembali. Balas STOP untuk berhenti.".to_owned()
            } else {
                "Belum ada langganan notif otomatis yang terhubung. Kirim: cek <kode order> untuk mengaktifkan."
                    .to_owned()
            };
            enqueue_bot_reply(shop_id, None, &msg.sender, body).await?;
            return Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some(if updated > 0 {
                    "optin_resume".to_owned()
                } else {
                    "optin_resume_empty".to_owned()
                }),
            });
        }
        _ => {}
    }

    let ctx = find_latest_shop_context(&msg.sender).await?;
    let cmd_name = match &cmd {
        BotCommand::Harga => "harga",
        BotCommand::Jam => "jam",
        BotCommand::Toko => "toko",
        BotCommand::Help => "help",
        _ => "help",
    };

    let Some(ctx) = ctx else {
        enqueue_bot_reply(None, None, &msg.sender, build_help_message(None)).await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some(if cmd == BotCommand::Help {
                "bot_help_no_order".to_owned()
            } else {
                format!("bot_{cmd_name}_no_order")
            }),
        });
    };

    // Free shops do not run the Pro keyword bot; direct customer to shop WA and catalog.
    if ctx.shop.plan != Plan::Pro {
        let mut lines = vec![
            format!(
                "Untuk info lebih lanjut tentang {}, hubungi toko langsung.",
                ctx.shop.name
            ),
            format!("Halaman toko: {}", shop_catalog_url(&ctx.shop.slug)),
        ];
        if let Some(ref wa) = ctx.branch.whatsapp
            && !wa.is_empty()
        {
            lines.push(format!("Chat toko: {}", wa_me_link(wa, None)));
        }
        enqueue_bot_reply(Some(ctx.shop.id), None, &msg.sender, lines.join("\n")).await?;
        return Ok(WebhookProcessOutcome {
            status: "processed",
            action: Some(format!("bot_{cmd_name}_gratis")),
        });
    }

    match cmd {
        BotCommand::Harga => {
            let body = format!(
                "Katalog dan harga {}:\n{}",
                ctx.shop.name,
                shop_catalog_url(&ctx.shop.slug)
            );
            enqueue_bot_reply(Some(ctx.shop.id), None, &msg.sender, body).await?;
            Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some("bot_harga".to_owned()),
            })
        }
        BotCommand::Jam => {
            let mut lines = vec![
                format!("Jam buka {}:", ctx.shop.name),
                format_opening_hours_text(ctx.shop.opening_hours.as_ref()),
            ];
            if let Some(ref addr) = ctx.branch.address
                && !addr.trim().is_empty()
            {
                lines.push(format!("Alamat: {addr}"));
            }
            enqueue_bot_reply(Some(ctx.shop.id), None, &msg.sender, lines.join("\n")).await?;
            Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some("bot_jam".to_owned()),
            })
        }
        BotCommand::Toko => {
            let body = match ctx.branch.whatsapp.as_deref().filter(|s| !s.is_empty()) {
                Some(wa) => format!("Chat langsung ke {}:\n{}", ctx.shop.name, wa_me_link(wa, None)),
                None => format!("Info kontak {}:\n{}", ctx.shop.name, shop_catalog_url(&ctx.shop.slug)),
            };
            enqueue_bot_reply(Some(ctx.shop.id), None, &msg.sender, body).await?;
            Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some("bot_toko".to_owned()),
            })
        }
        _ => {
            enqueue_bot_reply(Some(ctx.shop.id), None, &msg.sender, build_help_message(Some(&ctx))).await?;
            Ok(WebhookProcessOutcome {
                status: "processed",
                action: Some("bot_help".to_owned()),
            })
        }
    }
}

fn split_first_word(text: &str) -> Option<(&str, &str)> {
    let mut parts = text.splitn(2, char::is_whitespace);
    let head = parts.next()?.trim();
    if head.is_empty() {
        return None;
    }
    let tail = parts.next().map(str::trim).unwrap_or("");
    Some((head, tail))
}
