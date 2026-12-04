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

pub fn today_in(tz: &str) -> Date {
    laravel::now()
        .in_tz(tz)
        .map(|z| z.date())
        .unwrap_or_else(|_| laravel::now().date())
}

pub fn add_days(date: Date, days: i32) -> Date {
    date.plus(i64::from(days).days())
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

pub fn format_date_id(date: Date) -> String {
    format!("{} {} {}", date.day(), month_short_id(date.month()), date.year())
}

pub fn format_datetime_tz(ts: Timestamp, tz: &str) -> String {
    let zoned = ts.in_tz(tz).unwrap_or_else(|_| ts.in_tz("UTC").unwrap());
    format!(
        "{} {} {}, {:02}.{:02}",
        zoned.day(),
        month_short_id(zoned.month()),
        zoned.year(),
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
