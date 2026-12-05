//! Pure rules for CRM campaign messages and automatic campaign triggers (PRD E3).

use laravel::time::civil::Date;

use crate::models::CampaignKind;
use crate::support::format::add_days;
use crate::support::privacy::first_name;

/// Fills {nama} (first name only), {voucher} and {link_toko}. Unknown braces stay as typed.
pub fn render_campaign_message(template: &str, name: &str, voucher: Option<&str>, shop_url: &str) -> String {
    let filled = template
        .replace("{nama}", &first_name(name))
        .replace("{voucher}", voucher.unwrap_or(""))
        .replace("{link_toko}", shop_url);
    filled
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

pub struct AutoDefault {
    pub name: &'static str,
    pub template: &'static str,
    pub trigger_days: Option<i32>,
    pub help_when: &'static str,
}

pub fn auto_default(kind: CampaignKind) -> AutoDefault {
    match kind {
        CampaignKind::CuciUlang | CampaignKind::Manual => AutoDefault {
            name: "Pengingat cuci ulang",
            template: "Halo {nama}, sepatumu sudah waktunya dicuci lagi nih. Pesan di {link_toko}",
            trigger_days: Some(30),
            help_when: "Masuk antrean X hari setelah order terakhir selesai.",
        },
        CampaignKind::AjakanBalik => AutoDefault {
            name: "Ajakan balik",
            template: "Halo {nama}, lama nggak mampir. Sepatu kesayangan sudah kangen dicuci? Pesan di {link_toko}",
            trigger_days: None,
            help_when: "Masuk antrean saat pelanggan lebih dari 60 hari tidak order (segmen tidur).",
        },
        CampaignKind::UlangTahun => AutoDefault {
            name: "Ucapan ulang tahun",
            template: "Selamat ulang tahun, {nama}! Semoga harimu menyenangkan. Salam dari kami: {link_toko}",
            trigger_days: None,
            help_when: "Masuk antrean di hari ulang tahun, bila tanggal lahir diisi.",
        },
    }
}

/// A missed daily run still catches up for a week; older orders are left to "ajakan balik".
pub const REMINDER_GRACE_DAYS: i32 = 7;

pub fn due_for_wash_reminder(last_order_day: Date, today: Date, days: i32) -> bool {
    today >= add_days(last_order_day, days) && today < add_days(last_order_day, days + REMINDER_GRACE_DAYS)
}

fn is_leap(year: i16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Same month and day in the shop's calendar; 29 Feb birthdays are greeted on 28 Feb in other years.
pub fn is_birthday(birth: Date, today: Date) -> bool {
    if birth.month() == 2 && birth.day() == 29 && !is_leap(today.year()) {
        return today.month() == 2 && today.day() == 28;
    }
    birth.month() == today.month() && birth.day() == today.day()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn fills_variables_with_first_name() {
        let msg = render_campaign_message(
            "Halo {nama}, kode {voucher} di {link_toko} {lain}",
            "Rina Ayu",
            Some("HEMAT10"),
            "https://s.id",
        );
        assert_eq!(msg, "Halo Rina, kode HEMAT10 di https://s.id {lain}");
        assert_eq!(
            render_campaign_message("Hai {nama} {voucher}  ", "Budi", None, "x"),
            "Hai Budi"
        );
    }

    #[test]
    fn wash_reminder_window() {
        let last = d("2026-11-01");
        assert!(!due_for_wash_reminder(last, d("2026-11-30"), 30));
        assert!(due_for_wash_reminder(last, d("2026-12-01"), 30));
        assert!(due_for_wash_reminder(last, d("2026-12-07"), 30));
        assert!(!due_for_wash_reminder(last, d("2026-12-08"), 30));
    }

    #[test]
    fn birthday_matches_month_and_day_with_leap_fallback() {
        assert!(is_birthday(d("1995-12-05"), d("2026-12-05")));
        assert!(!is_birthday(d("1995-12-05"), d("2026-12-06")));
        assert!(is_birthday(d("2000-02-29"), d("2026-02-28")));
        assert!(is_birthday(d("2000-02-29"), d("2028-02-29")));
        assert!(!is_birthday(d("2000-02-29"), d("2028-02-28")));
    }
}
