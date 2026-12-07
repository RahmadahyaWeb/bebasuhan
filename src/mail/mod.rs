use laravel::mail::Mailable;

#[derive(Mailable)]
#[mail(
    subject = "[Bebasuhan] Perangkat WA Fonnte ({slot}) terputus",
    view = "mail.wa-disconnect-alert"
)]
pub struct WaDisconnectAlertMail {
    pub slot: String,
    pub reason: String,
    pub checked_at: String,
}

#[derive(Mailable)]
#[mail(subject = "Undangan staf {shop_name} di Bebasuhan", view = "mail.staff-invitation")]
pub struct StaffInvitationMail {
    pub shop_name: String,
    pub inviter_name: String,
    pub invite_url: String,
    pub branch_name: Option<String>,
}

#[derive(Mailable)]
#[mail(
    subject = "[Bebasuhan] Bukti bayar {number} dari {shop_name}",
    view = "mail.invoice-proof-alert"
)]
pub struct InvoiceProofAlertMail {
    pub number: String,
    pub shop_name: String,
    pub shop_slug: String,
    pub total: String,
    pub period: String,
    pub branch_count: i32,
    pub admin_url: String,
}

#[derive(Mailable)]
#[mail(
    subject = "[Bebasuhan] Permintaan standee dari {shop_name}",
    view = "mail.standee-request-alert"
)]
pub struct StandeeRequestAlertMail {
    pub shop_name: String,
    pub shop_slug: String,
    pub branch_name: String,
    pub quantity: i32,
    pub free_quantity: i32,
    pub recipient_name: String,
    pub phone: String,
    pub address: String,
    pub admin_url: String,
}
