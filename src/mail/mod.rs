use laravel::mail::Mailable;

#[derive(Mailable)]
#[mail(
    subject = "[Janjiyan] Perangkat WA Fonnte ({slot}) terputus",
    view = "mail.wa-disconnect-alert"
)]
pub struct WaDisconnectAlertMail {
    pub slot: String,
    pub reason: String,
    pub checked_at: String,
}
