use laravel::model::model;
use laravel::time::Timestamp;

/// Super-admin override for automated notices sent from the Bebasuhan number. `template = None` means system default.
#[model]
pub struct PlatformWaTemplate {
    pub id: u64,
    pub event: String,
    pub template: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PlatformWaTemplate {
    pub async fn template_for(event: &str) -> laravel::Result<Option<String>> {
        let row = Self::query().filter(Self::event.eq(event)).first().await?;
        Ok(row.and_then(|r| r.template).filter(|t| !t.trim().is_empty()))
    }
}
