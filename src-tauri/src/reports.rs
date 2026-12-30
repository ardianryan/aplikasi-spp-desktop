use chrono::{Duration, Local, NaiveDate};
use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, FormatAlign, Workbook};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ReportFilter {
    pub date_from: String,
    pub date_to: String,
    /// "all" | "bulanan" | "bebas"
    pub bill_type: String,
}

impl Default for ReportFilter {
    fn default() -> Self {
        let today = Local::now().format("%Y-%m-%d").to_string();
        Self {
            date_from: today.clone(),
            date_to: today,
            bill_type: "all".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CashierReportRow {
    pub cashier_name: String,
    pub trx_count: i64,
    pub cash_amount: f64,
    pub transfer_amount: f64,
    pub savings_amount: f64,
    pub total_amount: f64,
}

#[derive(Debug, Clone)]
pub struct TransactionReportRow {
    pub transaction_code: String,
    pub created_at: String,
    pub student_name: String,
    pub class_name: String,
    pub payment_method: String,
    pub items_summary: String,
    pub bulanan_amount: f64,
    pub bebas_amount: f64,
    pub total_amount: f64,
}

#[derive(Debug, Clone)]
pub struct CategoryReportRow {
    pub label: String,
    pub kind: String, // "Bulanan (SPP)" / "Bebas" / "Kelas"
    pub trx_count: i64,
    pub total_amount: f64,
}

#[derive(Debug, Clone, Default)]
pub struct ReportBundle {
    pub grand_total: f64,
    pub bulanan_total: f64,
    pub bebas_total: f64,
    pub cash_total: f64,
    pub transfer_total: f64,
    pub savings_total: f64,
    pub transaction_count: usize,
    pub cashier_rows: Vec<CashierReportRow>,
    pub transaction_rows: Vec<TransactionReportRow>,
    pub pos_rows: Vec<CategoryReportRow>,
    pub class_rows: Vec<CategoryReportRow>,
}

pub fn normalize_bill_type(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "bulanan" | "spp" => "bulanan".to_string(),
        "bebas" | "awal_tahun" => "bebas".to_string(),
        _ => "all".to_string(),
    }
}

pub fn bill_type_label(bill_type: &str) -> &'static str {
    match bill_type {
        "bulanan" => "Bulanan (SPP)",
        "bebas" => "Bebas (Awal Tahun, dll)",
        _ => "Semua Jenis",
    }
}

pub fn format_idr(amount: f64) -> String {
    let rounded = amount.round() as i64;
    let is_neg = rounded < 0;
    let digits = rounded.abs().to_string();
    let mut out = String::new();
    let chars: Vec<char> = digits.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(*ch);
    }
    if is_neg {
        format!("-Rp {}", out)
    } else {
        format!("Rp {}", out)
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn get_setting(conn: &Connection, key: &str, default: &str) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1 LIMIT 1;",
        [key],
        |row| row.get::<_, String>(0),
    )
    .ok()
    .filter(|v| !v.trim().is_empty())
    .unwrap_or_else(|| default.to_string())
}

pub fn parse_date_bounds(date_from: &str, date_to: &str) -> Result<(String, String, String, String), String> {
    let from = NaiveDate::parse_from_str(date_from.trim(), "%Y-%m-%d")
        .map_err(|_| "Format tanggal mulai tidak valid (gunakan YYYY-MM-DD).".to_string())?;
    let to = NaiveDate::parse_from_str(date_to.trim(), "%Y-%m-%d")
        .map_err(|_| "Format tanggal akhir tidak valid (gunakan YYYY-MM-DD).".to_string())?;
    if to < from {
        return Err("Tanggal akhir tidak boleh lebih awal dari tanggal mulai.".to_string());
    }
    let start_ts = format!("{} 00:00:00", from.format("%Y-%m-%d"));
    let end_exclusive = format!("{} 00:00:00", (to + Duration::days(1)).format("%Y-%m-%d"));
    Ok((
        from.format("%Y-%m-%d").to_string(),
        to.format("%Y-%m-%d").to_string(),
        start_ts,
        end_exclusive,
    ))
}

pub fn query_report_bundle(conn: &Connection, filter: &ReportFilter) -> Result<ReportBundle, String> {
    let (_, _, start_ts, end_exclusive) = parse_date_bounds(&filter.date_from, &filter.date_to)?;
    let bill_type = normalize_bill_type(&filter.bill_type);

    let sql = "
        SELECT p.id,
               p.transaction_code,
               p.created_at,
               COALESCE(s.nama, '-') AS student_name,
               COALESCE(s.kelas, c.name, '-') AS class_name,
               COALESCE(p.payment_method_id, 'cash') AS method_id,
               COALESCE(pm.name, p.payment_method_id, 'Tunai') AS method_name,
               COALESCE(u.nama, 'Petugas Kasir') AS cashier_name,
               p.total_amount,
               COALESCE(p.notes, '') AS notes
        FROM payments p
        LEFT JOIN students s ON p.student_id = s.id
        LEFT JOIN classrooms c ON s.classroom_id = c.id
        LEFT JOIN payment_methods pm ON p.payment_method_id = pm.id
        LEFT JOIN users u ON p.received_by = u.id
        WHERE p.created_at >= ?1 AND p.created_at < ?2
        ORDER BY p.created_at ASC;
    ";

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| format!("Gagal menyiapkan kueri laporan: {}", e))?;

    let raw_payments: Vec<(String, String, String, String, String, String, String, String, f64, String)> = stmt
        .query_map([&start_ts, &end_exclusive], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })
        .map_err(|e| format!("Gagal membaca data pembayaran: {}", e))?
        .filter_map(|r| r.ok())
        .collect();

    let mut detail_stmt = conn
        .prepare(
            "SELECT pt.name, pt.type, pd.amount
             FROM payment_details pd
             JOIN payment_assignments pa ON pd.payment_assignment_id = pa.id
             JOIN payment_types pt ON pa.payment_type_id = pt.id
             WHERE pd.payment_id = ?1;",
        )
        .map_err(|e| format!("Gagal menyiapkan kueri rincian pos: {}", e))?;

    let mut bundle = ReportBundle::default();
    let mut cashier_map: BTreeMap<String, CashierReportRow> = BTreeMap::new();
    let mut pos_map: BTreeMap<(String, String), (i64, f64)> = BTreeMap::new();
    let mut class_map: BTreeMap<String, (i64, f64)> = BTreeMap::new();

    for (pid, code, created_at, student_name, class_name, method_id, method_name, cashier_name, raw_total, notes) in raw_payments {
        let details: Vec<(String, String, f64)> = detail_stmt
            .query_map([&pid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .ok()
            .map(|it| it.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();

        let mut bulanan_amt = 0.0;
        let mut bebas_amt = 0.0;
        let mut item_names: Vec<String> = Vec::new();

        for (pt_name, pt_type, amt) in &details {
            let is_bulanan = pt_type.eq_ignore_ascii_case("bulanan");
            if is_bulanan {
                bulanan_amt += *amt;
            } else {
                bebas_amt += *amt;
            }
            let include_pos = bill_type == "all"
                || (bill_type == "bulanan" && is_bulanan)
                || (bill_type == "bebas" && !is_bulanan);
            if include_pos {
                if !item_names.contains(pt_name) {
                    item_names.push(pt_name.clone());
                }
                let kind_label = if is_bulanan {
                    "Bulanan (SPP)".to_string()
                } else {
                    "Bebas".to_string()
                };
                let entry = pos_map.entry((pt_name.clone(), kind_label)).or_insert((0, 0.0));
                entry.0 += 1;
                entry.1 += *amt;
            }
        }

        let display_total = match bill_type.as_str() {
            "bulanan" => {
                if bulanan_amt <= 0.0 {
                    continue;
                }
                bulanan_amt
            }
            "bebas" => {
                if bebas_amt <= 0.0 {
                    continue;
                }
                bebas_amt
            }
            _ => raw_total,
        };

        let items_summary = if !item_names.is_empty() {
            item_names.join(", ")
        } else if !notes.trim().is_empty() {
            notes.trim().to_string()
        } else {
            "-".to_string()
        };

        bundle.grand_total += display_total;
        bundle.bulanan_total += bulanan_amt;
        bundle.bebas_total += bebas_amt;
        bundle.transaction_count += 1;

        let ml = method_id.to_lowercase();
        let entry = cashier_map.entry(cashier_name.clone()).or_insert(CashierReportRow {
            cashier_name: cashier_name.clone(),
            trx_count: 0,
            cash_amount: 0.0,
            transfer_amount: 0.0,
            savings_amount: 0.0,
            total_amount: 0.0,
        });
        entry.trx_count += 1;
        entry.total_amount += display_total;

        if ml.contains("cash") || ml.contains("tunai") {
            bundle.cash_total += display_total;
            entry.cash_amount += display_total;
        } else if ml.contains("tabung") || ml.contains("saving") {
            bundle.savings_total += display_total;
            entry.savings_amount += display_total;
        } else {
            bundle.transfer_total += display_total;
            entry.transfer_amount += display_total;
        }

        let cls_entry = class_map.entry(class_name.clone()).or_insert((0, 0.0));
        cls_entry.0 += 1;
        cls_entry.1 += display_total;

        bundle.transaction_rows.push(TransactionReportRow {
            transaction_code: code,
            created_at,
            student_name,
            class_name,
            payment_method: method_name,
            items_summary,
            bulanan_amount: bulanan_amt,
            bebas_amount: bebas_amt,
            total_amount: display_total,
        });
    }

    bundle.cashier_rows = cashier_map.into_values().collect();
    bundle.pos_rows = pos_map
        .into_iter()
        .map(|((label, kind), (trx_count, total_amount))| CategoryReportRow {
            label,
            kind,
            trx_count,
            total_amount,
        })
        .collect();
    bundle.pos_rows.sort_by(|a, b| b.total_amount.partial_cmp(&a.total_amount).unwrap_or(std::cmp::Ordering::Equal));

    bundle.class_rows = class_map
        .into_iter()
        .map(|(label, (trx_count, total_amount))| CategoryReportRow {
            label,
            kind: "Kelas".to_string(),
            trx_count,
            total_amount,
        })
        .collect();
    bundle.class_rows.sort_by(|a, b| a.label.cmp(&b.label));

    Ok(bundle)
}

pub fn export_report_xlsx(
    conn: &Connection,
    bundle: &ReportBundle,
    filter: &ReportFilter,
) -> Result<PathBuf, String> {
    let (norm_from, norm_to, _, _) = parse_date_bounds(&filter.date_from, &filter.date_to)?;
    let school_name = get_setting(conn, "school_name", "Partisipasi Sekolah");
    let bill_type = normalize_bill_type(&filter.bill_type);

    let out_dir = dirs::download_dir()
        .or_else(dirs::data_dir)
        .ok_or_else(|| "Folder unduhan pengguna tidak tersedia.".to_string())?;
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Gagal menyiapkan folder unduhan: {}", e))?;

    let safe_from = norm_from.replace('-', "");
    let safe_to = norm_to.replace('-', "");
    let filename = format!("Laporan_Partisipasi_{}_{}_{}.xlsx", bill_type, safe_from, safe_to);
    let out_path = out_dir.join(filename);

    let mut workbook = Workbook::new();

    let title_fmt = Format::new()
        .set_bold()
        .set_font_size(14)
        .set_font_color(Color::RGB(0x0F172A));
    let subtitle_fmt = Format::new()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x475569));
    let header_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x1E3A8A))
        .set_font_color(Color::White)
        .set_align(FormatAlign::Center);
    let label_fmt = Format::new().set_bold();
    let money_fmt = Format::new().set_num_format("#,##0");
    let total_money_fmt = Format::new()
        .set_bold()
        .set_num_format("#,##0")
        .set_background_color(Color::RGB(0xEFF6FF));
    let total_label_fmt = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xEFF6FF));

    // Sheet 1: Ringkasan & Kasir
    let s1 = workbook.add_worksheet();
    s1.set_name("Ringkasan & Kasir").map_err(|e| e.to_string())?;
    s1.write_with_format(0, 0, format!("Laporan Penerimaan - {}", school_name), &title_fmt)
        .map_err(|e| e.to_string())?;
    s1.write_with_format(
        1,
        0,
        format!(
            "Periode: {} s.d. {} | Jenis Tagihan: {}",
            filter.date_from,
            filter.date_to,
            bill_type_label(&bill_type)
        ),
        &subtitle_fmt,
    )
    .map_err(|e| e.to_string())?;

    let summary_items = [
        ("Total Penerimaan", bundle.grand_total),
        ("Subtotal Bulanan (SPP)", bundle.bulanan_total),
        ("Subtotal Bebas (Awal Tahun, dll)", bundle.bebas_total),
        ("Kas Tunai", bundle.cash_total),
        ("Transfer Bank / Lainnya", bundle.transfer_total),
        ("Debet Tabungan", bundle.savings_total),
    ];
    for (i, (label, val)) in summary_items.iter().enumerate() {
        let r = 3 + i as u32;
        s1.write_with_format(r, 0, *label, &label_fmt).map_err(|e| e.to_string())?;
        s1.write_number_with_format(r, 1, *val, &money_fmt).map_err(|e| e.to_string())?;
    }
    s1.write_with_format(9, 0, "Jumlah Transaksi", &label_fmt).map_err(|e| e.to_string())?;
    s1.write_number(9, 1, bundle.transaction_count as f64).map_err(|e| e.to_string())?;

    let kh = 11u32;
    let k_headers = ["Nama Kasir", "Jml Transaksi", "Kas Tunai", "Transfer Bank", "Debet Tabungan", "Total"];
    for (c, h) in k_headers.iter().enumerate() {
        s1.write_with_format(kh, c as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    for (idx, row) in bundle.cashier_rows.iter().enumerate() {
        let r = kh + 1 + idx as u32;
        s1.write(r, 0, &row.cashier_name).map_err(|e| e.to_string())?;
        s1.write_number(r, 1, row.trx_count as f64).map_err(|e| e.to_string())?;
        s1.write_number_with_format(r, 2, row.cash_amount, &money_fmt).map_err(|e| e.to_string())?;
        s1.write_number_with_format(r, 3, row.transfer_amount, &money_fmt).map_err(|e| e.to_string())?;
        s1.write_number_with_format(r, 4, row.savings_amount, &money_fmt).map_err(|e| e.to_string())?;
        s1.write_number_with_format(r, 5, row.total_amount, &money_fmt).map_err(|e| e.to_string())?;
    }
    s1.set_column_width(0, 30).map_err(|e| e.to_string())?;
    s1.set_column_width(1, 16).map_err(|e| e.to_string())?;
    for c in 2..=5u16 {
        s1.set_column_width(c, 18).map_err(|e| e.to_string())?;
    }

    // Sheet 2: Rincian Transaksi
    let s2 = workbook.add_worksheet();
    s2.set_name("Rincian Transaksi").map_err(|e| e.to_string())?;
    let t_headers = [
        "No",
        "Kode Transaksi",
        "Waktu",
        "Siswa",
        "Kelas",
        "Metode",
        "Pos Pembayaran",
        "Bulanan (SPP)",
        "Bebas",
        "Total",
    ];
    for (c, h) in t_headers.iter().enumerate() {
        s2.write_with_format(0, c as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    for (idx, row) in bundle.transaction_rows.iter().enumerate() {
        let r = 1 + idx as u32;
        s2.write_number(r, 0, (idx + 1) as f64).map_err(|e| e.to_string())?;
        s2.write(r, 1, &row.transaction_code).map_err(|e| e.to_string())?;
        s2.write(r, 2, &row.created_at).map_err(|e| e.to_string())?;
        s2.write(r, 3, &row.student_name).map_err(|e| e.to_string())?;
        s2.write(r, 4, &row.class_name).map_err(|e| e.to_string())?;
        s2.write(r, 5, &row.payment_method).map_err(|e| e.to_string())?;
        s2.write(r, 6, &row.items_summary).map_err(|e| e.to_string())?;
        s2.write_number_with_format(r, 7, row.bulanan_amount, &money_fmt).map_err(|e| e.to_string())?;
        s2.write_number_with_format(r, 8, row.bebas_amount, &money_fmt).map_err(|e| e.to_string())?;
        s2.write_number_with_format(r, 9, row.total_amount, &money_fmt).map_err(|e| e.to_string())?;
    }
    let tr = 1 + bundle.transaction_rows.len() as u32;
    s2.write_with_format(tr, 6, "TOTAL", &total_label_fmt).map_err(|e| e.to_string())?;
    s2.write_number_with_format(tr, 7, bundle.bulanan_total, &total_money_fmt).map_err(|e| e.to_string())?;
    s2.write_number_with_format(tr, 8, bundle.bebas_total, &total_money_fmt).map_err(|e| e.to_string())?;
    s2.write_number_with_format(tr, 9, bundle.grand_total, &total_money_fmt).map_err(|e| e.to_string())?;
    let widths = [5, 22, 20, 26, 12, 16, 30, 16, 16, 16];
    for (c, w) in widths.iter().enumerate() {
        s2.set_column_width(c as u16, *w as f64).map_err(|e| e.to_string())?;
    }

    // Sheet 3: Per Pos & Kelas
    let s3 = workbook.add_worksheet();
    s3.set_name("Per Pos & Kelas").map_err(|e| e.to_string())?;
    s3.write_with_format(0, 0, "Rekap Per Pos Pembayaran", &label_fmt).map_err(|e| e.to_string())?;
    for (c, h) in ["Pos Pembayaran", "Kategori", "Jml Item", "Total"].iter().enumerate() {
        s3.write_with_format(1, c as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    for (idx, row) in bundle.pos_rows.iter().enumerate() {
        let r = 2 + idx as u32;
        s3.write(r, 0, &row.label).map_err(|e| e.to_string())?;
        s3.write(r, 1, &row.kind).map_err(|e| e.to_string())?;
        s3.write_number(r, 2, row.trx_count as f64).map_err(|e| e.to_string())?;
        s3.write_number_with_format(r, 3, row.total_amount, &money_fmt).map_err(|e| e.to_string())?;
    }

    let cr = 4 + bundle.pos_rows.len() as u32;
    s3.write_with_format(cr, 0, "Rekap Per Kelas", &label_fmt).map_err(|e| e.to_string())?;
    for (c, h) in ["Kelas", "Jml Transaksi", "Total"].iter().enumerate() {
        s3.write_with_format(cr + 1, c as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
    }
    for (idx, row) in bundle.class_rows.iter().enumerate() {
        let r = cr + 2 + idx as u32;
        s3.write(r, 0, &row.label).map_err(|e| e.to_string())?;
        s3.write_number(r, 1, row.trx_count as f64).map_err(|e| e.to_string())?;
        s3.write_number_with_format(r, 2, row.total_amount, &money_fmt).map_err(|e| e.to_string())?;
    }
    s3.set_column_width(0, 30).map_err(|e| e.to_string())?;
    s3.set_column_width(1, 18).map_err(|e| e.to_string())?;
    s3.set_column_width(2, 16).map_err(|e| e.to_string())?;
    s3.set_column_width(3, 18).map_err(|e| e.to_string())?;

    workbook
        .save(&out_path)
        .map_err(|e| format!("Gagal menyimpan file Excel: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o600));
    }

    Ok(out_path)
}

pub fn generate_report_print_html(
    conn: &Connection,
    bundle: &ReportBundle,
    filter: &ReportFilter,
) -> String {
    let school_name = html_escape(&get_setting(conn, "school_name", "Nama Sekolah"));
    let school_address = html_escape(&get_setting(conn, "school_address", "Alamat Sekolah"));
    let committee_name = html_escape(&get_setting(conn, "committee_name", ""));
    let bill_type = normalize_bill_type(&filter.bill_type);
    let printed_at = Local::now().format("%d/%m/%Y %H:%M").to_string();

    let mut trx_html = String::new();
    if bundle.transaction_rows.is_empty() {
        trx_html.push_str(
            "<tr><td colspan='9' style='text-align:center;padding:16px;color:#64748b;'>Tidak ada transaksi pada periode dan filter ini.</td></tr>",
        );
    } else {
        for (i, r) in bundle.transaction_rows.iter().enumerate() {
            trx_html.push_str(&format!(
                "<tr><td>{}</td><td class='mono'>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class='num'>{}</td><td class='num'>{}</td><td class='num'><b>{}</b></td></tr>",
                i + 1,
                html_escape(&r.transaction_code),
                html_escape(&r.created_at),
                html_escape(&r.student_name),
                html_escape(&r.class_name),
                html_escape(&r.items_summary),
                format_idr(r.bulanan_amount),
                format_idr(r.bebas_amount),
                format_idr(r.total_amount),
            ));
        }
    }

    let mut cashier_html = String::new();
    for r in &bundle.cashier_rows {
        cashier_html.push_str(&format!(
            "<tr><td>{}</td><td class='num'>{}</td><td class='num'>{}</td><td class='num'>{}</td><td class='num'>{}</td><td class='num'><b>{}</b></td></tr>",
            html_escape(&r.cashier_name),
            r.trx_count,
            format_idr(r.cash_amount),
            format_idr(r.transfer_amount),
            format_idr(r.savings_amount),
            format_idr(r.total_amount),
        ));
    }

    let mut pos_html = String::new();
    for r in &bundle.pos_rows {
        pos_html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td class='num'>{}</td><td class='num'><b>{}</b></td></tr>",
            html_escape(&r.label),
            html_escape(&r.kind),
            r.trx_count,
            format_idr(r.total_amount),
        ));
    }

    let mut class_html = String::new();
    for r in &bundle.class_rows {
        class_html.push_str(&format!(
            "<tr><td>{}</td><td class='num'>{}</td><td class='num'><b>{}</b></td></tr>",
            html_escape(&r.label),
            r.trx_count,
            format_idr(r.total_amount),
        ));
    }

    let committee_line = if !committee_name.is_empty() {
        format!("<h3>{}</h3>", committee_name)
    } else {
        String::new()
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="UTF-8">
<title>Laporan Penerimaan - {school_name}</title>
<style>
  @page {{ size: A4 portrait; margin: 14mm; }}
  body {{ font-family: Arial, Helvetica, sans-serif; color: #0f172a; font-size: 11px; margin: 0; padding: 16px; }}
  .header {{ text-align: center; border-bottom: 2px solid #0f172a; padding-bottom: 8px; margin-bottom: 12px; }}
  .header h2 {{ margin: 2px 0; font-size: 16px; }}
  .header h3 {{ margin: 2px 0; font-size: 13px; color: #334155; }}
  .header p {{ margin: 2px 0; color: #475569; font-size: 10px; }}
  .meta {{ display: flex; justify-content: space-between; margin-bottom: 12px; font-size: 10px; color: #334155; }}
  .cards {{ display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-bottom: 14px; }}
  .card {{ border: 1px solid #cbd5e1; border-radius: 6px; padding: 8px 10px; background: #f8fafc; }}
  .card .lbl {{ font-size: 9px; color: #64748b; text-transform: uppercase; }}
  .card .val {{ font-size: 14px; font-weight: bold; margin-top: 2px; }}
  h4 {{ margin: 14px 0 6px; font-size: 12px; color: #1e3a8a; border-bottom: 1px solid #e2e8f0; padding-bottom: 3px; }}
  table {{ width: 100%; border-collapse: collapse; margin-bottom: 8px; font-size: 10px; }}
  th, td {{ border: 1px solid #cbd5e1; padding: 5px 6px; text-align: left; }}
  th {{ background: #e2e8f0; font-weight: bold; }}
  td.num, th.num {{ text-align: right; white-space: nowrap; }}
  .mono {{ font-family: monospace; font-size: 9px; }}
  .sig {{ margin-top: 28px; display: flex; justify-content: flex-end; }}
  .sig-box {{ width: 220px; text-align: center; }}
  .print-btn {{ position: fixed; top: 12px; right: 12px; padding: 8px 14px; background: #1e3a8a; color: #fff; border: none; border-radius: 6px; cursor: pointer; font-weight: bold; }}
  @media print {{ .print-btn {{ display: none; }} body {{ padding: 0; }} }}
</style>
</head>
<body>
<button class="print-btn" onclick="window.print()">Cetak / Simpan PDF</button>
<div class="header">
  {committee_line}
  <h2>{school_name}</h2>
  <p>{school_address}</p>
</div>
<div class="meta">
  <div><b>Periode:</b> {date_from} s.d. {date_to} &nbsp;|&nbsp; <b>Filter:</b> {filter_label}</div>
  <div><b>Dicetak:</b> {printed_at} &nbsp;|&nbsp; <b>Transaksi:</b> {trx_count}</div>
</div>
<div class="cards">
  <div class="card"><div class="lbl">Total Penerimaan</div><div class="val">{grand_total}</div></div>
  <div class="card"><div class="lbl">Bulanan (SPP)</div><div class="val">{bulanan_total}</div></div>
  <div class="card"><div class="lbl">Bebas (Awal Tahun, dll)</div><div class="val">{bebas_total}</div></div>
  <div class="card"><div class="lbl">Kas Tunai</div><div class="val">{cash_total}</div></div>
  <div class="card"><div class="lbl">Transfer Bank / Lainnya</div><div class="val">{transfer_total}</div></div>
  <div class="card"><div class="lbl">Debet Tabungan</div><div class="val">{savings_total}</div></div>
</div>
<h4>Rekap Per Petugas Kasir</h4>
<table>
  <thead><tr><th>Kasir</th><th class="num">Transaksi</th><th class="num">Tunai</th><th class="num">Transfer</th><th class="num">Tabungan</th><th class="num">Total</th></tr></thead>
  <tbody>{cashier_html}</tbody>
</table>
<h4>Rincian Transaksi</h4>
<table>
  <thead><tr><th>No</th><th>Kode</th><th>Waktu</th><th>Siswa</th><th>Kelas</th><th>Pos Pembayaran</th><th class="num">Bulanan</th><th class="num">Bebas</th><th class="num">Total</th></tr></thead>
  <tbody>{trx_html}</tbody>
  <tfoot><tr><th colspan="6" style="text-align:right;">TOTAL</th><th class="num">{bulanan_total}</th><th class="num">{bebas_total}</th><th class="num">{grand_total}</th></tr></tfoot>
</table>
<h4>Rekap Per Pos Pembayaran</h4>
<table>
  <thead><tr><th>Pos Pembayaran</th><th>Kategori</th><th class="num">Item</th><th class="num">Total</th></tr></thead>
  <tbody>{pos_html}</tbody>
</table>
<h4>Rekap Per Kelas</h4>
<table>
  <thead><tr><th>Kelas</th><th class="num">Transaksi</th><th class="num">Total</th></tr></thead>
  <tbody>{class_html}</tbody>
</table>
<div class="sig">
  <div class="sig-box">
    <div>Bendahara / Petugas Kasir,</div>
    <div style="height:56px;"></div>
    <div><b>( .............................. )</b></div>
  </div>
</div>
</body>
</html>"#,
        committee_line = committee_line,
        school_name = school_name,
        school_address = school_address,
        date_from = html_escape(&filter.date_from),
        date_to = html_escape(&filter.date_to),
        filter_label = html_escape(bill_type_label(&bill_type)),
        printed_at = html_escape(&printed_at),
        trx_count = bundle.transaction_count,
        grand_total = format_idr(bundle.grand_total),
        bulanan_total = format_idr(bundle.bulanan_total),
        bebas_total = format_idr(bundle.bebas_total),
        cash_total = format_idr(bundle.cash_total),
        transfer_total = format_idr(bundle.transfer_total),
        savings_total = format_idr(bundle.savings_total),
        cashier_html = cashier_html,
        trx_html = trx_html,
        pos_html = pos_html,
        class_html = class_html,
    )
}

pub fn print_report_pdf(
    conn: &Connection,
    bundle: &ReportBundle,
    filter: &ReportFilter,
) -> Result<(), String> {
    let html_content = generate_report_print_html(conn, bundle, filter);

    let reports_dir = dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("me.ppti.partisipasi-sekolah")
        .join("reports");
    std::fs::create_dir_all(&reports_dir)
        .map_err(|e| format!("Gagal membuat direktori laporan privat: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&reports_dir, std::fs::Permissions::from_mode(0o700));
    }

    if let Ok(entries) = std::fs::read_dir(&reports_dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }

    let suffix = uuid::Uuid::new_v4().to_string().replace('-', "");
    let tmp_path = reports_dir.join(format!("laporan_{}.html", &suffix[..8]));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .and_then(|mut f| {
            use std::io::Write;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = f.set_permissions(std::fs::Permissions::from_mode(0o600));
            }
            f.write_all(html_content.as_bytes())
        })
        .map_err(|e| format!("Gagal menulis berkas cetak laporan: {}", e))?;

    #[cfg(windows)]
    {
        let normalized_path = tmp_path.display().to_string().replace('\\', "/");
        let file_url = format!("file:///{}", normalized_path.replace(' ', "%20"));
        let edge_candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            "msedge.exe",
        ];
        let mut launched = false;
        for exe in &edge_candidates {
            if std::process::Command::new(exe)
                .args([&format!("--app={}", file_url), "--window-size=960,800"])
                .spawn()
                .is_ok()
            {
                launched = true;
                break;
            }
        }
        if !launched {
            let _ = open::that(&tmp_path);
        }
    }

    #[cfg(not(windows))]
    {
        let _ = open::that(&tmp_path);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE settings (id TEXT PRIMARY KEY, key TEXT UNIQUE, value TEXT);
             CREATE TABLE users (id TEXT PRIMARY KEY, nama TEXT);
             CREATE TABLE classrooms (id TEXT PRIMARY KEY, name TEXT);
             CREATE TABLE students (id TEXT PRIMARY KEY, nama TEXT, kelas TEXT, classroom_id TEXT);
             CREATE TABLE payment_methods (id TEXT PRIMARY KEY, name TEXT);
             CREATE TABLE payment_types (id TEXT PRIMARY KEY, name TEXT, type TEXT);
             CREATE TABLE payment_assignments (id TEXT PRIMARY KEY, payment_type_id TEXT);
             CREATE TABLE payments (id TEXT PRIMARY KEY, transaction_code TEXT, student_id TEXT, payment_method_id TEXT, received_by TEXT, total_amount REAL, notes TEXT, created_at TEXT);
             CREATE TABLE payment_details (id TEXT PRIMARY KEY, payment_id TEXT, payment_assignment_id TEXT, amount REAL);

             INSERT INTO settings VALUES ('s1', 'school_name', 'SMAN 1 <Test>');
             INSERT INTO users VALUES ('u1', 'Kasir A');
             INSERT INTO classrooms VALUES ('c1', 'X IPA 1');
             INSERT INTO students VALUES ('st1', 'Budi <script>', 'X IPA 1', 'c1');
             INSERT INTO payment_methods VALUES ('cash', 'Tunai');
             INSERT INTO payment_types VALUES ('pt1', 'SPP Bulanan', 'bulanan');
             INSERT INTO payment_types VALUES ('pt2', 'Awal Tahun', 'bebas');
             INSERT INTO payment_assignments VALUES ('pa1', 'pt1');
             INSERT INTO payment_assignments VALUES ('pa2', 'pt2');
             INSERT INTO payments VALUES ('p1', 'TRX-001', 'st1', 'cash', 'u1', 350000, '', '2026-12-23 09:00:00');
             INSERT INTO payment_details VALUES ('d1', 'p1', 'pa1', 150000);
             INSERT INTO payment_details VALUES ('d2', 'p1', 'pa2', 200000);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn test_query_report_bundle_split_bulanan_bebas() {
        let conn = setup_test_db();
        let filter_all = ReportFilter {
            date_from: "2026-12-23".to_string(),
            date_to: "2026-12-23".to_string(),
            bill_type: "all".to_string(),
        };
        let bundle = query_report_bundle(&conn, &filter_all).unwrap();
        assert_eq!(bundle.grand_total, 350000.0);
        assert_eq!(bundle.bulanan_total, 150000.0);
        assert_eq!(bundle.bebas_total, 200000.0);
        assert_eq!(bundle.transaction_count, 1);
        assert_eq!(bundle.pos_rows.len(), 2);
        assert_eq!(bundle.class_rows.len(), 1);

        let filter_bulanan = ReportFilter {
            bill_type: "bulanan".to_string(),
            ..filter_all
        };
        let b_bulanan = query_report_bundle(&conn, &filter_bulanan).unwrap();
        assert_eq!(b_bulanan.grand_total, 150000.0);
        assert_eq!(b_bulanan.pos_rows.len(), 1);
    }

    #[test]
    fn test_generate_report_print_html_escapes_xss() {
        let conn = setup_test_db();
        let filter = ReportFilter {
            date_from: "2026-12-23".to_string(),
            date_to: "2026-12-23".to_string(),
            bill_type: "all".to_string(),
        };
        let bundle = query_report_bundle(&conn, &filter).unwrap();
        let html = generate_report_print_html(&conn, &bundle, &filter);
        assert!(html.contains("Budi &lt;script&gt;"));
        assert!(!html.contains("Budi <script>"));
        assert!(html.contains("SMAN 1 &lt;Test&gt;"));
    }

    #[test]
    fn test_export_report_xlsx_creates_file() {
        let conn = setup_test_db();
        let filter = ReportFilter {
            date_from: "2026-12-23".to_string(),
            date_to: "2026-12-23".to_string(),
            bill_type: "all".to_string(),
        };
        let bundle = query_report_bundle(&conn, &filter).unwrap();
        let path = export_report_xlsx(&conn, &bundle, &filter).unwrap();
        assert!(path.exists());
        let meta = std::fs::metadata(&path).unwrap();
        assert!(meta.len() > 1000);
        let _ = std::fs::remove_file(path);
    }
}
