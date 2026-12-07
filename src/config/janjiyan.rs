use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct JanjiyanConfig {
    #[env("ROOT_DOMAIN", default = "bebasuhan.com")]
    pub root_domain: String,
    #[env("JANJIYAN_WA_NUMBER")]
    pub wa_number: Option<String>,
    #[env("JANJIYAN_WA_NUMBER_BACKUP")]
    pub wa_number_backup: Option<String>,
    #[env("SUPER_ADMIN_EMAIL")]
    pub super_admin_email: Option<String>,
    #[env("SUPER_ADMIN_WA_PHONE")]
    pub super_admin_wa_phone: Option<String>,
    /// Bebasuhan's own static QRIS, made dynamic per Pro invoice.
    #[env("JANJIYAN_QRIS_STATIC")]
    pub qris_static: Option<String>,
    #[env("JANJIYAN_BANK_NAME")]
    pub bank_name: Option<String>,
    #[env("JANJIYAN_BANK_ACCOUNT")]
    pub bank_account: Option<String>,
    #[env("JANJIYAN_BANK_HOLDER")]
    pub bank_holder: Option<String>,
}
