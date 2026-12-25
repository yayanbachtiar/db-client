//! Query telemetry helpers (execution log, byte-size estimation, formatting)
//! and pure domain verification logic for production write unlocking.

use chrono::Local;
use serde_json::Value;

pub const DEFAULT_QUERY_LOG_CAPACITY: usize = 50;

/// Single entry recorded in the TablePlus-style "Show Query" drawer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryLogEntry {
    pub timestamp: String,
    pub sql: String,
    pub execution_ms: u64,
    pub row_count: usize,
    pub payload_bytes: usize,
    pub is_error: bool,
}

impl QueryLogEntry {
    pub fn now(
        sql: String,
        execution_ms: u64,
        row_count: usize,
        payload_bytes: usize,
        is_error: bool,
    ) -> Self {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
        Self {
            timestamp,
            sql,
            execution_ms,
            row_count,
            payload_bytes,
            is_error,
        }
    }
}

/// Appends a query log entry, keeping only the newest `max_entries` items.
pub fn push_query_log(log: &mut Vec<QueryLogEntry>, entry: QueryLogEntry, max_entries: usize) {
    if max_entries == 0 {
        log.clear();
        return;
    }
    log.insert(0, entry);
    if log.len() > max_entries {
        log.truncate(max_entries);
    }
}

/// Estimates the wire/display size of stringified table rows in bytes.
pub fn estimate_rows_bytes(rows: &[Vec<String>]) -> usize {
    rows.iter()
        .flat_map(|row| row.iter())
        .map(|cell| cell.len() + 1)
        .sum()
}

/// Estimates the approximate size of JSON-decoded query result rows in bytes.
pub fn estimate_json_rows_bytes(rows: &[Vec<Value>]) -> usize {
    rows.iter()
        .flat_map(|row| row.iter())
        .map(|val| match val {
            Value::Null => 4,
            Value::Bool(b) => if *b { 4 } else { 5 },
            Value::Number(n) => n.to_string().len(),
            Value::String(s) => s.len(),
            other => other.to_string().len(),
        })
        .sum()
}

/// Formats a byte count concisely for the footer status bar (`B`, `KB`, `MB`).
pub fn format_bytes(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{:.2} MB", b / MB)
    }
}

/// Verifies the password entered to temporarily unlock writes on a `production` connection
/// against the password stored in the OS Keychain.
pub fn verify_production_unlock_password(
    stored: Option<&str>,
    input: &str,
) -> Result<(), &'static str> {
    if input.is_empty() {
        return Err("Password wajib diisi untuk membuka akses write production.");
    }
    match stored {
        Some(expected) if expected == input => Ok(()),
        Some(_) => Err("Password tidak cocok dengan yang tersimpan di Keychain."),
        None => Err("Password koneksi tidak ditemukan di Keychain."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formats_bytes_across_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024 * 2 + 512 * 1024), "2.50 MB");
    }

    #[test]
    fn estimates_row_and_json_sizes() {
        let rows = vec![vec!["abc".to_string(), "12".to_string()]];
        assert_eq!(estimate_rows_bytes(&rows), 7);

        let json_rows = vec![vec![json!("hello"), json!(123), json!(null), json!(true)]];
        assert_eq!(estimate_json_rows_bytes(&json_rows), 5 + 3 + 4 + 4);
    }

    #[test]
    fn query_log_keeps_newest_entries_bounded() {
        let mut log = Vec::new();
        for i in 0..5 {
            push_query_log(
                &mut log,
                QueryLogEntry {
                    timestamp: format!("t{i}"),
                    sql: format!("SELECT {i}"),
                    execution_ms: i,
                    row_count: 1,
                    payload_bytes: 4,
                    is_error: false,
                },
                3,
            );
        }
        assert_eq!(log.len(), 3);
        assert_eq!(log[0].sql, "SELECT 4");
        assert_eq!(log[2].sql, "SELECT 2");
    }

    #[test]
    fn verifies_production_unlock_password() {
        assert!(verify_production_unlock_password(Some("secret"), "secret").is_ok());
        assert!(verify_production_unlock_password(Some("secret"), "wrong").is_err());
        assert!(verify_production_unlock_password(Some("secret"), "").is_err());
        assert!(verify_production_unlock_password(None, "secret").is_err());
    }
}
