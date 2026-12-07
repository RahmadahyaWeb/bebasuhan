use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Shop, ShopMember, User};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WaMessageKind {
    OrderNotice,
    OwnerNotice,
    BotReply,
    SystemAlert,
}

impl WaMessageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OrderNotice => "order_notice",
            Self::OwnerNotice => "owner_notice",
            Self::BotReply => "bot_reply",
            Self::SystemAlert => "system_alert",
        }
    }

    pub fn parse_allowed(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "order_notice" => Some(Self::OrderNotice),
            "owner_notice" => Some(Self::OwnerNotice),
            "bot_reply" => Some(Self::BotReply),
            "system_alert" => Some(Self::SystemAlert),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WaMessageStatus {
    Queued,
    Sending,
    Sent,
    Failed,
}

#[model]
pub struct WaMessage {
    pub id: u64,
    pub shop_id: Option<u64>,
    pub order_id: Option<u64>,
    pub to_phone: String,
    pub body: String,
    pub kind: WaMessageKind,
    #[default]
    pub status: WaMessageStatus,
    #[default]
    pub attempts: i32,
    pub next_retry_at: Option<Timestamp>,
    pub last_error: Option<String>,
    pub provider_id: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Option<Shop>>,
    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
}

impl WaMessage {
    pub fn for_shop(scope: &ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(Some(scope.shop_id)))
    }
}

pub struct WaMessagePolicy;

#[policy]
impl WaMessagePolicy {
    pub async fn view(user: &User, msg: &WaMessage) -> laravel::Result<Access> {
        if user.is_admin {
            return Ok(Access::allow());
        }
        let Some(shop_id) = msg.shop_id else {
            return Ok(Access::deny_as_not_found());
        };
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if !member.is_owner() {
            return Ok(Access::deny("Hanya owner yang bisa melihat log pesan WA toko."));
        }
        Ok(Access::allow())
    }
}

#[factory(WaMessage)]
pub struct WaMessageFactory;

impl WaMessageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WaMessage> {
        let suffix = fake.unique().number::<u64>(10_000_000..=99_999_999);
        create!(WaMessage {
            shop: Shop::factory(),
            to_phone: format!("6281{suffix}"),
            body: "Notifikasi order Bebasuhan",
            kind: WaMessageKind::OrderNotice,
            status: WaMessageStatus::Queued,
            created_at: laravel::now(),
        })
    }

    pub fn owner_notice(self) -> Self {
        self.state(|m, _| m.kind(WaMessageKind::OwnerNotice))
    }

    pub fn system_alert(self) -> Self {
        self.state(|m, _| m.shop_id(None::<u64>).kind(WaMessageKind::SystemAlert))
    }
}
