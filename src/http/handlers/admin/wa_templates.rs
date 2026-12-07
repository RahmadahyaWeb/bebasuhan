use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::admin;
use crate::models::User;
use crate::support::wa_templates::{OFFICIAL_WA_EVENTS, normalize_official_template_input, validate_official_template};

#[laravel::input]
#[validate(authenticated)]
pub struct OfficialTemplatesForm {
    pub tpl_diterima: Option<String>,
    pub tpl_lunas: Option<String>,
    pub tpl_siap_diambil: Option<String>,
    pub tpl_diantar: Option<String>,
    pub tpl_selesai: Option<String>,
    pub tpl_pickup_reminder: Option<String>,
}

impl OfficialTemplatesForm {
    fn raw(&self, key: &str) -> &str {
        match key {
            "diterima" => self.tpl_diterima.as_deref(),
            "lunas" => self.tpl_lunas.as_deref(),
            "siap_diambil" => self.tpl_siap_diambil.as_deref(),
            "diantar" => self.tpl_diantar.as_deref(),
            "selesai" => self.tpl_selesai.as_deref(),
            _ => self.tpl_pickup_reminder.as_deref(),
        }
        .unwrap_or("")
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<OfficialTemplatesForm>,
) -> laravel::Result<Redirect> {
    let entries: Vec<_> = OFFICIAL_WA_EVENTS
        .iter()
        .map(|&event| (event, normalize_official_template_input(event, form.raw(event.key()))))
        .collect();
    for (event, template) in &entries {
        if let Some(msg) = validate_official_template(template.as_deref()) {
            invalid!(format!("tpl_{}", event.key()) => msg);
        }
    }

    admin::save_wa_templates(&user, &entries).await?;
    Ok(Redirect::to("/wa").with("status", "Template resmi WA Otomatis tersimpan."))
}
