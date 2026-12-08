use laravel::time::civil::{Date, Weekday};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::OpeningHours;

pub fn rupiah(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 4);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let grouped: String = out.chars().rev().collect();
    format!("{sign}Rp{grouped}")
}

/// "6281234567890" → "0812-3456-7890", like the Next.js `formatPhone`.
pub fn phone_display(phone: &str) -> String {
    let Some(rest) = phone.strip_prefix("62") else {
        return phone.to_owned();
    };
    let local = format!("0{rest}");
    if local.len() > 8 && local.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &local[..4], &local[4..8], &local[8..])
    } else {
        local
    }
}

pub fn today_in(tz: &str) -> Date {
    laravel::now()
        .in_tz(tz)
        .map(|z| z.date())
        .unwrap_or_else(|_| laravel::now().date())
}

pub fn add_days(date: Date, days: i32) -> Date {
    date.plus(i64::from(days).days())
}

/// Midnight of a shop-local date as an instant.
pub fn shop_day_start(date: Date, tz: &str) -> Timestamp {
    date.at(0, 0, 0, 0)
        .in_tz(tz)
        .or_else(|_| date.at(0, 0, 0, 0).in_tz("UTC"))
        .map(|z| z.timestamp())
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

/// Shop-local date of an instant.
pub fn local_date(ts: Timestamp, tz: &str) -> Date {
    ts.in_tz(tz)
        .map(|z| z.date())
        .unwrap_or_else(|_| ts.in_tz("UTC").unwrap().date())
}

pub fn utc_range_for_shop_today(tz: &str) -> (Timestamp, Timestamp) {
    let today = today_in(tz);
    let tomorrow = add_days(today, 1);
    let start = today
        .at(0, 0, 0, 0)
        .in_tz(tz)
        .map(|z| z.timestamp())
        .unwrap_or_else(|_| today.at(0, 0, 0, 0).in_tz("UTC").unwrap().timestamp());
    let end = tomorrow
        .at(0, 0, 0, 0)
        .in_tz(tz)
        .map(|z| z.timestamp())
        .unwrap_or_else(|_| tomorrow.at(0, 0, 0, 0).in_tz("UTC").unwrap().timestamp());
    (start, end)
}

pub fn weekday_id(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "Senin",
        Weekday::Tuesday => "Selasa",
        Weekday::Wednesday => "Rabu",
        Weekday::Thursday => "Kamis",
        Weekday::Friday => "Jumat",
        Weekday::Saturday => "Sabtu",
        Weekday::Sunday => "Minggu",
    }
}

pub fn month_long_id(month: i8) -> &'static str {
    match month {
        1 => "Januari",
        2 => "Februari",
        3 => "Maret",
        4 => "April",
        5 => "Mei",
        6 => "Juni",
        7 => "Juli",
        8 => "Agustus",
        9 => "September",
        10 => "Oktober",
        11 => "November",
        12 => "Desember",
        _ => "",
    }
}

pub fn today_heading_id(tz: &str) -> String {
    let zoned = laravel::now()
        .in_tz(tz)
        .unwrap_or_else(|_| laravel::now().in_tz("UTC").unwrap());
    format!(
        "{}, {} {}",
        weekday_id(zoned.weekday()),
        zoned.day(),
        month_long_id(zoned.month())
    )
}

pub fn month_short_id(month: i8) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "Mei",
        6 => "Jun",
        7 => "Jul",
        8 => "Agu",
        9 => "Sep",
        10 => "Okt",
        11 => "Nov",
        12 => "Des",
        _ => "",
    }
}

/// "29 Nov 2026", like the Next.js `formatDay`.
pub fn format_date_id(date: Date) -> String {
    format!("{} {} {}", date.day(), month_short_id(date.month()), date.year())
}

pub fn weekday_short_id(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "Sen",
        Weekday::Tuesday => "Sel",
        Weekday::Wednesday => "Rab",
        Weekday::Thursday => "Kam",
        Weekday::Friday => "Jum",
        Weekday::Saturday => "Sab",
        Weekday::Sunday => "Min",
    }
}

/// "Min, 29 Nov", like the Next.js `formatDate` (estimates, pickup dates, report days).
pub fn format_date_short_id(date: Date) -> String {
    format!(
        "{}, {} {}",
        weekday_short_id(date.weekday()),
        date.day(),
        month_short_id(date.month())
    )
}

/// "29 Nov, 20.16" in the shop's timezone, like the Next.js `formatDateTime` (no year).
pub fn format_datetime_tz(ts: Timestamp, tz: &str) -> String {
    let zoned = ts.in_tz(tz).unwrap_or_else(|_| ts.in_tz("UTC").unwrap());
    format!(
        "{} {}, {:02}.{:02}",
        zoned.day(),
        month_short_id(zoned.month()),
        zoned.hour(),
        zoned.minute()
    )
}

#[derive(Clone, Debug)]
pub struct OpenStatus {
    pub open: bool,
    pub today_key: &'static str,
    pub closes_at: Option<String>,
    pub opens_at: Option<String>,
}

pub fn open_now(hours: &OpeningHours, tz: &str) -> OpenStatus {
    let zoned = laravel::now().in_tz(tz).unwrap_or_else(|_| laravel::now());
    let (today_key, day_hours) = match zoned.weekday() {
        Weekday::Monday => ("mon", &hours.mon),
        Weekday::Tuesday => ("tue", &hours.tue),
        Weekday::Wednesday => ("wed", &hours.wed),
        Weekday::Thursday => ("thu", &hours.thu),
        Weekday::Friday => ("fri", &hours.fri),
        Weekday::Saturday => ("sat", &hours.sat),
        Weekday::Sunday => ("sun", &hours.sun),
    };
    let hhmm = format!("{:02}:{:02}", zoned.hour(), zoned.minute());

    match day_hours {
        Some(h) => {
            let open = hhmm >= h.open && hhmm < h.close;
            OpenStatus {
                open,
                today_key,
                closes_at: open.then(|| h.close.replace(':', ".")),
                opens_at: (!open && hhmm < h.open).then(|| h.open.replace(':', ".")),
            }
        }
        None => OpenStatus {
            open: false,
            today_key,
            closes_at: None,
            opens_at: None,
        },
    }
}
