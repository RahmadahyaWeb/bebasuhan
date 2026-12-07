use laravel::time::Timestamp;
use laravel::time::civil::Date;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, Worksheet, XlsxError};

use crate::actions::customers::customer_stats_for_shop;
use crate::actions::expenses::{self, Period};
use crate::models::{Order, OrderItem, OrderSource, WaOptinStatus};
use crate::support::format::{add_days, shop_day_start};
use crate::support::tenant::ShopScope;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportType {
    Orders,
    Customers,
    Expenses,
}

impl ExportType {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "orders" => Some(Self::Orders),
            "customers" => Some(Self::Customers),
            "expenses" => Some(Self::Expenses),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Orders => "orders",
            Self::Customers => "customers",
            Self::Expenses => "expenses",
        }
    }
}

const RUPIAH: &str = "\"Rp\"#,##0";

enum Cell {
    Text(String),
    Int(i64),
    Money(i64),
    DateTime(Option<ExcelDateTime>),
    Date(Option<ExcelDateTime>),
}

// Excel dates carry no timezone: write the shop's wall-clock time so the sheet reads like the dashboard.
fn local_dt(ts: Option<Timestamp>, tz: &str) -> Option<ExcelDateTime> {
    let dt = ts?.in_tz(tz).ok()?.datetime();
    ExcelDateTime::from_ymd(dt.year() as u16, dt.month() as u8, dt.day() as u8)
        .ok()?
        .and_hms(dt.hour() as u16, dt.minute() as u8, 0)
        .ok()
}

fn excel_date(d: Option<Date>) -> Option<ExcelDateTime> {
    let d = d?;
    ExcelDateTime::from_ymd(d.year() as u16, d.month() as u8, d.day() as u8).ok()
}

fn sheet(ws: &mut Worksheet, name: &str, cols: &[(&str, f64)], rows: Vec<Vec<Cell>>) -> Result<(), XlsxError> {
    ws.set_name(name)?;
    ws.set_freeze_panes(1, 0)?;
    let bold = Format::new().set_bold();
    let money = Format::new().set_num_format(RUPIAH);
    let datetime = Format::new().set_num_format("dd/mm/yyyy hh:mm");
    let date = Format::new().set_num_format("dd/mm/yyyy");
    for (c, (header, width)) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *header, &bold)?;
        ws.set_column_width(c as u16, *width)?;
    }
    for (r, row) in rows.into_iter().enumerate() {
        let r = r as u32 + 1;
        for (c, cell) in row.into_iter().enumerate() {
            let c = c as u16;
            match cell {
                Cell::Text(s) => ws.write_string(r, c, s).map(|_| ())?,
                Cell::Int(n) => ws.write_number(r, c, n as f64).map(|_| ())?,
                Cell::Money(n) => ws.write_number_with_format(r, c, n as f64, &money).map(|_| ())?,
                Cell::DateTime(Some(d)) => ws.write_datetime_with_format(r, c, &d, &datetime).map(|_| ())?,
                Cell::Date(Some(d)) => ws.write_datetime_with_format(r, c, &d, &date).map(|_| ())?,
                Cell::DateTime(None) | Cell::Date(None) => {}
            }
        }
    }
    Ok(())
}

/// Owner-only, Pro-only .xlsx export (PRD E6). Returns the bytes and the download file name.
pub async fn build(scope: &ShopScope, kind: ExportType, period: Period) -> laravel::Result<(Vec<u8>, String)> {
    scope.require_owner()?;
    if !scope.shop.is_pro() {
        return Err(laravel::abort(403));
    }
    let tz = scope.shop.timezone.as_str();
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let xlsx = |e: XlsxError| laravel::Error::msg(e.to_string());

    match kind {
        ExportType::Orders => {
            let mut q = Order::query().with(Order::branch).with(Order::customer).filter(
                Order::shop_id.eq(scope.shop_id)
                    & Order::created_at.ge(shop_day_start(period.from, tz))
                    & Order::created_at.lt(shop_day_start(period.to, tz)),
            );
            if let Some(b) = period.branch_id {
                q = q.filter(Order::branch_id.eq(b));
            }
            let orders = q
                .order_by(Order::created_at.asc())
                .order_by(Order::id.asc())
                .get()
                .await?;
            let items = OrderItem::query()
                .filter(
                    OrderItem::shop_id.eq(scope.shop_id)
                        & OrderItem::order_id.is_in(orders.iter().map(|o| o.id).collect::<Vec<_>>()),
                )
                .get()
                .await?;
            let rows = orders
                .iter()
                .map(|o| {
                    vec![
                        Cell::Text(o.code.clone()),
                        Cell::DateTime(local_dt(Some(o.created_at), tz)),
                        Cell::Text(o.branch.name.clone()),
                        Cell::Text(o.customer.name.clone()),
                        Cell::Text(if o.customer.anonymized_at.is_some() {
                            String::new()
                        } else {
                            o.customer.phone.clone()
                        }),
                        Cell::Text(
                            if o.source == OrderSource::Online {
                                "Online"
                            } else {
                                "Toko"
                            }
                            .into(),
                        ),
                        Cell::Text(o.status.default_label().into()),
                        Cell::Text(o.pay_status.label().into()),
                        Cell::DateTime(local_dt(o.paid_at, tz)),
                        Cell::Int(items.iter().filter(|i| i.order_id == o.id).count() as i64),
                        Cell::Money(o.subtotal.into()),
                        Cell::Money(o.pickup_fee.into()),
                        Cell::Money(o.storage_fee.into()),
                        Cell::Money(o.discount.into()),
                        Cell::Text(o.voucher_code.clone().unwrap_or_default()),
                        Cell::Money(o.total.into()),
                    ]
                })
                .collect();
            sheet(
                ws,
                "Order",
                &[
                    ("Kode", 14.0),
                    ("Tanggal masuk", 18.0),
                    ("Cabang", 16.0),
                    ("Pelanggan", 22.0),
                    ("No. WA", 16.0),
                    ("Sumber", 10.0),
                    ("Status", 18.0),
                    ("Status bayar", 18.0),
                    ("Tanggal lunas", 18.0),
                    ("Pasang", 8.0),
                    ("Subtotal", 14.0),
                    ("Ongkir", 12.0),
                    ("Biaya simpan", 13.0),
                    ("Diskon", 12.0),
                    ("Voucher", 14.0),
                    ("Total", 14.0),
                ],
                rows,
            )
            .map_err(xlsx)?;
        }
        ExportType::Customers => {
            let rows = customer_stats_for_shop(scope.shop_id)
                .await?
                .into_iter()
                .map(|c| {
                    vec![
                        Cell::Text(c.name),
                        Cell::Text(if c.anonymized { String::new() } else { c.phone }),
                        Cell::Int(c.order_count),
                        Cell::Money(c.paid_total),
                        Cell::DateTime(local_dt(c.last_order_at, tz)),
                        Cell::Text(c.segments.iter().map(|s| s.label()).collect::<Vec<_>>().join(", ")),
                        Cell::Text(c.tags.join(", ")),
                        Cell::Text(
                            if c.opt_in == Some(WaOptinStatus::Aktif) {
                                "Aktif"
                            } else {
                                ""
                            }
                            .into(),
                        ),
                        Cell::Text(if c.promo_opt_out { "Ya" } else { "" }.into()),
                        Cell::Date(excel_date(c.birth_date)),
                        Cell::Int(c.stamps.into()),
                    ]
                })
                .collect();
            sheet(
                ws,
                "Pelanggan",
                &[
                    ("Nama", 24.0),
                    ("No. WA", 16.0),
                    ("Total order", 12.0),
                    ("Belanja lunas", 15.0),
                    ("Order terakhir", 18.0),
                    ("Segmen", 20.0),
                    ("Tag", 20.0),
                    ("Notif WA", 10.0),
                    ("Jangan promo", 13.0),
                    ("Tanggal lahir", 14.0),
                    ("Stempel", 9.0),
                ],
                rows,
            )
            .map_err(xlsx)?;
        }
        ExportType::Expenses => {
            let list = expenses::list(scope, period).await?;
            let rows = list
                .rows
                .into_iter()
                .rev()
                .map(|r| {
                    vec![
                        Cell::Date(excel_date(Some(r.expense.expense_date))),
                        Cell::Text(r.branch_name),
                        Cell::Text(r.expense.category.label().into()),
                        Cell::Money(r.expense.amount.into()),
                        Cell::Text(r.expense.note.unwrap_or_default()),
                    ]
                })
                .collect();
            sheet(
                ws,
                "Pengeluaran",
                &[
                    ("Tanggal", 13.0),
                    ("Cabang", 16.0),
                    ("Kategori", 16.0),
                    ("Nominal", 14.0),
                    ("Catatan", 30.0),
                ],
                rows,
            )
            .map_err(xlsx)?;
        }
    }

    let bytes = wb.save_to_buffer().map_err(xlsx)?;
    let filename = format!(
        "bebasuhan-{}-{}_{}.xlsx",
        kind.key(),
        period.from,
        add_days(period.to, -1)
    );
    Ok((bytes, filename))
}
