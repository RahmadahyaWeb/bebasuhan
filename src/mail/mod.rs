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

#[derive(Mailable)]
#[mail(subject = "Undangan staf {shop_name} di Janjiyan", view = "mail.staff-invitation")]
pub struct StaffInvitationMail {
    pub shop_name: String,
    pub inviter_name: String,
    pub invite_url: String,
    pub branch_name: Option<String>,
}
