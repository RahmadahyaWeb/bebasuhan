//! Super-admin panel on `admin.` (PRD F2). Every route runs behind `middleware::admin::admin_only`.

pub mod audit;
pub mod invoice_activations;
pub mod invoice_rejections;
pub mod invoices;
pub mod shop_plans;
pub mod shop_suspensions;
pub mod shops;
pub mod standees;
pub mod wa;
pub mod wa_limits;
pub mod wa_slots;
pub mod wa_templates;

use laravel::validation::ValidRequest;

/// Shared by the forms that only carry an optional reason or note; `_form` scopes errors per row.
#[laravel::input]
#[validate(authenticated)]
pub struct ReasonForm {
    pub reason: Option<String>,
}

impl ReasonForm {
    pub fn reason(&self) -> &str {
        self.reason.as_deref().unwrap_or_default()
    }
}

pub type ReasonRequest = ValidRequest<ReasonForm>;
