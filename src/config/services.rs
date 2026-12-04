use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct FonnteConfig {
    #[env("FONNTE_TOKEN")]
    pub token: Option<String>,
    #[env("FONNTE_TOKEN_BACKUP")]
    pub backup_token: Option<String>,
    #[env("FONNTE_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
}
