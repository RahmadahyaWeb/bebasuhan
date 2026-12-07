use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Shop, ShopMember, ShopRole, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProofStatus {
    Menunggu,
    Disetujui,
    Ditolak,
}

#[model]
pub struct PaymentProof {
    pub id: u64,
    pub shop_id: u64,
    pub order_id: u64,
    pub path: String,
    #[default]
    pub status: ProofStatus,
    pub reject_reason: Option<String>,
    pub verified_by: Option<u64>,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub shop: BelongsTo<Shop>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to(foreign_key = "verified_by")]
    pub verifier: BelongsTo<Option<User>>,
}

impl PaymentProof {
    pub fn for_shop(scope: &crate::support::tenant::ShopScope) -> laravel::db::Builder<Self> {
        Self::query().filter(Self::shop_id.eq(scope.shop_id))
    }
}

pub struct PaymentProofPolicy;

#[policy]
impl PaymentProofPolicy {
    pub async fn view(user: &User, proof: &PaymentProof) -> laravel::Result<Access> {
        let Some((shop, member)) = ShopMember::find_active_for_user(user.id, proof.shop_id).await? else {
            return Ok(Access::deny_as_not_found());
        };
        if shop.is_suspended() {
            return Ok(Access::deny("Toko ini sedang ditangguhkan oleh Bebasuhan."));
        }
        if member.role == ShopRole::Staf {
            if !shop.is_pro() {
                return Ok(Access::deny("Akun staf hanya aktif saat toko memakai paket Pro."));
            }
            if let Some(branch_id) = member.branch_id {
                let order = Order::find(proof.order_id).await?;
                if order.is_none_or(|o| o.branch_id != branch_id) {
                    return Ok(Access::deny_as_not_found());
                }
            }
        }
        Ok(Access::allow())
    }
}

#[factory(PaymentProof)]
pub struct PaymentProofFactory;

impl PaymentProofFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PaymentProof> {
        let token = format!("proof/{:024}.webp", fake.unique().number::<u64>(1..=999_999_999));

        create!(PaymentProof {
            shop: Shop::factory(),
            order: Order::factory(),
            path: token,
            status: ProofStatus::Menunggu,
            created_at: laravel::now(),
        })
    }
}
