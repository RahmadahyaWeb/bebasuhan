use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct JanjiyanConfig {
    #[env("ROOT_DOMAIN", default = "janjiyan.web.id")]
    pub root_domain: String,
    #[env("JANJIYAN_WA_NUMBER")]
    pub wa_number: Option<String>,
}
