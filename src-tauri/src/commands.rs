use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use chrono::Local;

use crate::db::DbState;
use crate::sync::{
    apply_pull_payload, fetch_pull_payload, get_all_pending_records, get_sync_settings,
    mark_pushed_records_synced, upload_push_payload,
};

#[derive(Serialize, Deserialize, Clone)]
pub struct UserSession {
    pub token: String,
    pub nama: String,
    pub role: String,
}

pub async fn perform_sync_internal(db_state: &DbState, force_full: bool) -> Result<String, String> {
    let (api_url, api_key, api_token, last_synced_at) = {
        let conn = db_state.conn.lock().unwrap();
        let (url, key) = get_sync_settings(&conn);
        let token: String = conn
            .query_row(
                "SELECT token FROM user_tokens WHERE token NOT LIKE 'offline_pin_%' ORDER BY created_at DESC LIMIT 1;",
                [],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| {
                conn.query_row(
                    "SELECT value FROM settings WHERE key = 'api_token';",
                    [],
                    |row| row.get(0),
                )
                .unwrap_or_default()
            });
        let last_synced: String = if force_full {
            "".to_string()
        } else {
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'last_synced_at';",
                [],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| "".to_string())
        };
        (url, key, token, last_synced)
    };

    if api_key.is_empty() && api_token.is_empty() {
        return Err("Kredensial sinkronisasi kosong. Silakan masuk atau konfigurasi koneksi API terlebih dahulu.".to_string());
    }

    let pull_payload = fetch_pull_payload(&api_url, &api_key, &api_token, &last_synced_at).await?;

    let sync_time = {
        let mut conn = db_state.conn.lock().unwrap();
        conn.execute("PRAGMA foreign_keys = OFF;", [])
            .map_err(|e| format!("Gagal menonaktifkan foreign keys: {}", e))?;

        let sync_res: Result<String, String> = (|| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("Gagal memulai transaksi database: {}", e))?;
            let sync_time = apply_pull_payload(&tx, &pull_payload)?;
            tx.commit()
                .map_err(|e| format!("Gagal melakukan commit data sinkronisasi ke SQLite: {}", e))?;
            Ok(sync_time)
        })();

        let _ = conn.execute("PRAGMA foreign_keys = ON;", []);

        sync_res?
    };

    let (pending_payload, total_pending) = {
        let conn = db_state.conn.lock().unwrap();
        get_all_pending_records(&conn)?
    };

    let mut push_result = "Tidak ada data transaksi lokal baru untuk di-push.".to_string();
    if total_pending > 0 {
        let synced_ids =
            upload_push_payload(&api_url, &api_key, &api_token, &pending_payload, total_pending)
                .await?;
        let total_synced: usize = synced_ids.values().map(|v| v.len()).sum();

        {
            let conn = db_state.conn.lock().unwrap();
            mark_pushed_records_synced(&conn, &synced_ids)?;
        }
        push_result = format!(
            "Berhasil mensinkronkan {} dari {} transaksi lokal ke server.",
            total_synced, total_pending
        );
    }

    Ok(format!("Pull Sukses (Timestamp Server: {}). {}", sync_time, push_result))
}

pub async fn perform_sync(db_state: &DbState) -> Result<String, String> {
    perform_sync_internal(db_state, false).await
}

pub async fn perform_full_sync(db_state: &DbState) -> Result<String, String> {
    perform_sync_internal(db_state, true).await
}

pub fn save_exchanged_session(
    conn: &Connection,
    exchange: crate::sync::ExchangeCodeResult,
) -> Result<UserSession, String> {
    let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    if !exchange.api_key.is_empty() {
        conn.execute(
            "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'api_key', ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
            [&exchange.api_key],
        )
        .ok();
    }

    let uid = exchange.user.id;

    conn.execute(
        "INSERT INTO users (id, username, nama, role, is_active, created_at)
         VALUES (?, ?, ?, ?, 1, ?)
         ON CONFLICT(id) DO UPDATE SET nama = excluded.nama, role = excluded.role, is_active = 1;",
        params![uid, exchange.user.username, exchange.user.nama, exchange.user.role, now_str],
    )
    .map_err(|e| format!("Gagal menyimpan profil pengguna: {}", e))?;

    let token_id = Uuid::new_v4().to_string();
    let _ = conn.execute("DELETE FROM user_tokens;", []);
    conn.execute(
        "INSERT INTO user_tokens (id, user_id, token, created_at) VALUES (?, ?, ?, ?);",
        params![token_id, uid, exchange.token, now_str],
    )
    .map_err(|e| format!("Gagal menyimpan token sesi: {}", e))?;

    Ok(UserSession {
        token: exchange.token,
        nama: exchange.user.nama,
        role: exchange.user.role,
    })
}

pub fn logout_conn(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM user_tokens;", [])
        .map_err(|e| format!("Gagal logout: {}", e))?;
    Ok(())
}

fn hash_pin_with_salt(pin: &str, salt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"psk_offline_pin_v2:");
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(pin.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn hash_pin_pbkdf2(pin: &str, salt: &str) -> String {
    use pbkdf2::pbkdf2_hmac;
    let mut out = [0u8; 32];
    pbkdf2_hmac::<Sha256>(pin.as_bytes(), salt.as_bytes(), 100_000, &mut out);
    let hex_str: String = out.iter().map(|b| format!("{:02x}", b)).collect();
    format!("pbkdf2_v3${}", hex_str)
}

pub fn set_offline_pin_conn(conn: &Connection, pin: &str) -> Result<(), String> {
    let trimmed = pin.trim();
    if trimmed.len() != 6 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err("PIN harus berupa 6 digit angka.".to_string());
    }

    let salt: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'cashier_offline_pin_salt';",
            [],
            |row| row.get(0),
        )
        .unwrap_or_else(|_| {
            let new_salt = Uuid::new_v4().to_string().replace("-", "");
            let _ = conn.execute(
                "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'cashier_offline_pin_salt', ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                [&new_salt],
            );
            new_salt
        });

    let hashed = hash_pin_pbkdf2(trimmed, &salt);
    conn.execute(
        "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'cashier_offline_pin', ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
        [&hashed],
    )
    .map_err(|e| format!("Gagal menyimpan PIN offline: {}", e))?;

    // Ikat PIN offline ke user_id aktif saat PIN diset agar tidak berpindah ke user hasil sync lain
    if let Ok(active_uid) = conn.query_row(
        "SELECT id FROM users WHERE is_active = 1 ORDER BY created_at DESC LIMIT 1;",
        [],
        |row| row.get::<_, String>(0),
    ) {
        let _ = conn.execute(
            "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'cashier_offline_pin_user_id', ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
            [&active_uid],
        );
    }

    let _ = conn.execute(
        "DELETE FROM settings WHERE key IN ('offline_pin_failed_attempts', 'offline_pin_locked_until');",
        [],
    );
    Ok(())
}

pub fn has_offline_pin_conn(conn: &Connection) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM settings WHERE key = 'cashier_offline_pin' AND value IS NOT NULL AND length(value) > 0;",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    Ok(count > 0)
}

pub fn verify_offline_pin_conn(conn: &Connection, pin: &str) -> Result<Option<UserSession>, String> {
    let trimmed = pin.trim();
    let now_ts = chrono::Utc::now().timestamp();

    let locked_until: i64 = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'offline_pin_locked_until';",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);

    if locked_until > now_ts {
        let sisa = locked_until - now_ts;
        return Err(format!(
            "Terlalu banyak percobaan PIN salah. Silakan coba lagi dalam {} detik.",
            sisa
        ));
    }

    let salt: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'cashier_offline_pin_salt';",
            [],
            |row| row.get(0),
        )
        .unwrap_or_default();

    let stored_hash: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'cashier_offline_pin';",
            [],
            |row| row.get(0),
        )
        .ok();

    if let Some(expected) = stored_hash {
        let matched = if expected.starts_with("pbkdf2_v3$") {
            expected == hash_pin_pbkdf2(trimmed, &salt)
        } else {
            expected == hash_pin_with_salt(trimmed, &salt)
        };

        if matched {
            let _ = conn.execute(
                "DELETE FROM settings WHERE key IN ('offline_pin_failed_attempts', 'offline_pin_locked_until');",
                [],
            );
            if !expected.starts_with("pbkdf2_v3$") {
                let upgraded = hash_pin_pbkdf2(trimmed, &salt);
                let _ = conn.execute(
                    "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'cashier_offline_pin', ?)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
                    [&upgraded],
                );
            }

            let bound_uid: Option<String> = conn
                .query_row(
                    "SELECT value FROM settings WHERE key = 'cashier_offline_pin_user_id';",
                    [],
                    |row| row.get(0),
                )
                .ok()
                .filter(|s: &String| !s.trim().is_empty());

            let user: Option<(String, String, String)> = if let Some(ref uid) = bound_uid {
                conn.query_row(
                    "SELECT id, nama, role FROM users WHERE id = ?1 AND is_active = 1 LIMIT 1;",
                    [uid],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .ok()
            } else {
                conn.query_row(
                    "SELECT id, nama, role FROM users WHERE is_active = 1 ORDER BY created_at DESC LIMIT 1;",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .ok()
            };

            let (user_id, nama, role) = match user {
                Some(u) => u,
                None => {
                    return Err(
                        "Perangkat belum pernah dipasangkan dengan akun kasir. Silakan masuk secara daring terlebih dahulu."
                            .to_string(),
                    )
                }
            };
            let token = format!(
                "offline_pin_{}",
                &Uuid::new_v4().to_string().replace("-", "")[..16]
            );

            let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let token_id = Uuid::new_v4().to_string();
            let _ = conn.execute("DELETE FROM user_tokens;", []);
            let _ = conn.execute(
                "INSERT INTO user_tokens (id, user_id, token, created_at) VALUES (?, ?, ?, ?);",
                params![token_id, user_id, token, now_str],
            );

            return Ok(Some(UserSession { token, nama, role }));
        }
    }

    let failed: i64 = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'offline_pin_failed_attempts';",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
        + 1;

    let _ = conn.execute(
        "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'offline_pin_failed_attempts', ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
        [&failed.to_string()],
    );
    if failed >= 5 {
        let lock_ts = now_ts + 300;
        let _ = conn.execute(
            "INSERT INTO settings (id, key, value) VALUES (lower(hex(randomblob(16))), 'offline_pin_locked_until', ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
            [&lock_ts.to_string()],
        );
        let _ = conn.execute(
            "DELETE FROM settings WHERE key = 'offline_pin_failed_attempts';",
            [],
        );
    }

    Ok(None)
}

pub(crate) fn base64_encode(input: &[u8]) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let combined = (b0 << 16) | (b1 << 8) | b2;
        result.push(CHARS[((combined >> 18) & 0x3F) as usize] as char);
        result.push(CHARS[((combined >> 12) & 0x3F) as usize] as char);
        result.push(if chunk.len() > 1 {
            CHARS[((combined >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        result.push(if chunk.len() > 2 {
            CHARS[(combined & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base64_encode() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
