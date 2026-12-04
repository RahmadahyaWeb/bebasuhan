use laravel::auth::{Access, policy};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct WebhookLog {
    pub id: u64,
    pub provider: String,
    pub event_id: String,
    pub payload: serde_json::Value,
    pub processed_at: Option<Timestamp>,
    #[default]
    pub status: String,
    pub error: Option<String>,
    pub created_at: Timestamp,
}

pub struct WebhookLogPolicy;

#[policy]
impl WebhookLogPolicy {
    pub fn view(user: &User, _log: &WebhookLog) -> Access {
        if user.is_admin {
            Access::allow()
        } else {
            Access::deny("Hanya super-admin yang bisa melihat log webhook.")
        }
    }
}

#[factory(WebhookLog)]
pub struct WebhookLogFactory;

impl WebhookLogFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebhookLog> {
        let seq = fake.unique().number::<u64>(1..=999_999_999);
        create!(WebhookLog {
            provider: "fonnte",
            event_id: format!("fonnte:test-{seq}"),
            payload: serde_json::json!({ "sender": "6281234567890", "message": "cek SKL-123456" }),
            status: "received",
            created_at: laravel::now(),
        })
    }
}
