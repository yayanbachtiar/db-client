use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::driver::ConnectionConfig;
use crate::error::AppError;
use crate::i18n::Language;
use crate::masking::{MaskRule, default_mask_rules};
use crate::theme::{DensityMode, ThemeMode};

const CONNECTIONS_FILE: &str = "connections.json";
const SETTINGS_FILE: &str = "settings.json";

fn default_true() -> bool {
    true
}

/// Persisted user preferences (`language`, `theme`, `density`, `vibrancy`, privacy masking).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub density: DensityMode,
    #[serde(default)]
    pub vibrancy: bool,
    #[serde(default = "default_mask_rules")]
    pub mask_rules: Vec<MaskRule>,
    #[serde(default)]
    pub mask_on_production: bool,
    #[serde(default = "default_true")]
    pub mask_exports: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: ThemeMode::NeoBrutal,
            density: DensityMode::Compact,
            vibrancy: false,
            mask_rules: default_mask_rules(),
            mask_on_production: false,
            mask_exports: true,
        }
    }
}

pub fn load_settings_from(path: &Path) -> AppSettings {
    if !path.exists() {
        return AppSettings::default();
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_settings_to(path: &Path, settings: &AppSettings) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| AppError::Io(format!("Failed to serialize settings: {e}")))?;
    fs::write(path, json).map_err(|e| AppError::Io(e.to_string()))
}

pub fn load_settings() -> AppSettings {
    let Ok(dir) = data_dir() else {
        return AppSettings::default();
    };
    load_settings_from(&dir.join(SETTINGS_FILE))
}

pub fn save_settings(settings: &AppSettings) -> Result<(), AppError> {
    let path = data_dir()?.join(SETTINGS_FILE);
    save_settings_to(&path, settings)
}

/// Returns the app data directory path for storing connection metadata.
pub fn data_dir() -> Result<PathBuf, AppError> {
    let dirs = ProjectDirs::from("com", "yayanbachtiar", "latch")
        .ok_or_else(|| AppError::Io("Could not determine app data directory".into()))?;
    Ok(dirs.data_dir().to_path_buf())
}

/// Loads saved connections from the given path. Returns an empty list if the file doesn't exist.
pub fn load_connections_from(path: &Path) -> Result<Vec<ConnectionConfig>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| AppError::Io(e.to_string()))?;
    let connections: Vec<ConnectionConfig> =
        serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Corrupt metadata format: {e}")))?;
    Ok(connections)
}

/// Saves connection metadata (never passwords) to the given path.
pub fn save_connections_to(path: &Path, connections: &[ConnectionConfig]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(connections)
        .map_err(|e| AppError::Io(format!("Failed to serialize metadata: {e}")))?;
    fs::write(path, json).map_err(|e| AppError::Io(e.to_string()))
}

const HISTORY_FILE: &str = "history.json";
const SAVED_QUERIES_FILE: &str = "saved_queries.json";
const PINNED_TABLES_FILE: &str = "pinned_tables.json";
const WORKSPACES_FILE: &str = "workspaces.json";
const SAVED_VIEWS_FILE: &str = "saved_views.json";

/// Named table view preset persisting raw WHERE, sort order, hidden columns, and page size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableViewPreset {
    pub id: String,
    pub name: String,
    pub connection_id: String,
    #[serde(default)]
    pub schema: String,
    pub table: String,
    #[serde(default)]
    pub raw_where: Option<String>,
    #[serde(default)]
    pub sort_column: Option<String>,
    #[serde(default)]
    pub sort_desc: bool,
    #[serde(default)]
    pub hidden_columns: Vec<String>,
    #[serde(default)]
    pub page_size: usize,
}

/// Maximum SQL draft size persisted per tab (256 KB) to keep `workspaces.json` fast and small.
pub const MAX_PERSISTED_SQL_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSqlTab {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub sql: String,
}

/// Crash-safe per-connection workspace state (never stores result rows or credentials).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    #[serde(default)]
    pub sql_tabs: Vec<PersistedSqlTab>,
    #[serde(default)]
    pub active_sql_tab_id: u64,
    #[serde(default)]
    pub next_sql_tab_id: u64,
    #[serde(default)]
    pub open_tabs: Vec<String>,
    #[serde(default)]
    pub active_table: String,
}

fn cap_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    if let Err(e) = fs::write(&tmp_path, contents) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::Io(e.to_string()));
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::Io(e.to_string()));
    }
    Ok(())
}

pub fn load_workspaces_from(
    path: &Path,
) -> std::collections::HashMap<String, WorkspaceSnapshot> {
    if !path.exists() {
        return std::collections::HashMap::new();
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return std::collections::HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_workspaces_to(
    path: &Path,
    map: &std::collections::HashMap<String, WorkspaceSnapshot>,
) -> Result<(), AppError> {
    let sanitized: std::collections::HashMap<String, WorkspaceSnapshot> = map
        .iter()
        .map(|(conn_id, ws)| {
            let mut copy = ws.clone();
            for tab in &mut copy.sql_tabs {
                tab.sql = cap_utf8_bytes(&tab.sql, MAX_PERSISTED_SQL_BYTES);
            }
            (conn_id.clone(), copy)
        })
        .collect();
    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| AppError::Io(format!("Failed to serialize workspaces: {e}")))?;
    write_atomic(path, &json)
}

pub fn load_workspaces() -> std::collections::HashMap<String, WorkspaceSnapshot> {
    let Ok(dir) = data_dir() else {
        return std::collections::HashMap::new();
    };
    load_workspaces_from(&dir.join(WORKSPACES_FILE))
}

pub fn save_workspaces(
    map: &std::collections::HashMap<String, WorkspaceSnapshot>,
) -> Result<(), AppError> {
    let path = data_dir()?.join(WORKSPACES_FILE);
    save_workspaces_to(&path, map)
}

pub fn load_pinned_tables() -> std::collections::HashMap<String, std::collections::HashSet<String>> {
    let Ok(dir) = data_dir() else {
        return std::collections::HashMap::new();
    };
    let path = dir.join(PINNED_TABLES_FILE);
    if !path.exists() {
        return std::collections::HashMap::new();
    }
    let Ok(raw) = fs::read_to_string(&path) else {
        return std::collections::HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_pinned_tables(
    map: &std::collections::HashMap<String, std::collections::HashSet<String>>,
) -> Result<(), AppError> {
    let path = data_dir()?.join(PINNED_TABLES_FILE);
    let json = serde_json::to_string_pretty(map)
        .map_err(|e| AppError::Io(format!("Failed to serialize pinned tables: {e}")))?;
    write_atomic(&path, &json)
}

pub fn load_connections() -> Result<Vec<ConnectionConfig>, AppError> {
    let path = data_dir()?.join(CONNECTIONS_FILE);
    load_connections_from(&path)
}

pub fn save_connections(connections: &[ConnectionConfig]) -> Result<(), AppError> {
    let path = data_dir()?.join(CONNECTIONS_FILE);
    save_connections_to(&path, connections)
}

pub fn load_history_from(path: &Path) -> Result<Vec<String>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| AppError::Io(e.to_string()))?;
    let items: Vec<String> =
        serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Corrupt history format: {e}")))?;
    Ok(items)
}

pub fn save_history_to(path: &Path, items: &[String]) -> Result<(), AppError> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| AppError::Io(format!("Failed to serialize history: {e}")))?;
    write_atomic(path, &json)
}

pub fn load_history() -> Result<Vec<String>, AppError> {
    let path = data_dir()?.join(HISTORY_FILE);
    load_history_from(&path)
}

pub fn save_history(items: &[String]) -> Result<(), AppError> {
    let path = data_dir()?.join(HISTORY_FILE);
    save_history_to(&path, items)
}

pub fn load_saved_queries_from(path: &Path) -> Result<Vec<(String, String)>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| AppError::Io(e.to_string()))?;
    serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Corrupt bookmark format: {e}")))
}

pub fn save_saved_queries_to(path: &Path, items: &[(String, String)]) -> Result<(), AppError> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| AppError::Io(format!("Failed to serialize bookmarks: {e}")))?;
    write_atomic(path, &json)
}

pub fn load_saved_queries() -> Result<Vec<(String, String)>, AppError> {
    let path = data_dir()?.join(SAVED_QUERIES_FILE);
    load_saved_queries_from(&path)
}

pub fn save_saved_queries(items: &[(String, String)]) -> Result<(), AppError> {
    let path = data_dir()?.join(SAVED_QUERIES_FILE);
    save_saved_queries_to(&path, items)
}

pub fn load_saved_views_from(path: &Path) -> Vec<TableViewPreset> {
    if !path.exists() {
        return Vec::new();
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_saved_views_to(path: &Path, items: &[TableViewPreset]) -> Result<(), AppError> {
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| AppError::Io(format!("Failed to serialize saved views: {e}")))?;
    write_atomic(path, &json)
}

pub fn load_saved_views() -> Vec<TableViewPreset> {
    let Ok(dir) = data_dir() else {
        return Vec::new();
    };
    load_saved_views_from(&dir.join(SAVED_VIEWS_FILE))
}

pub fn save_saved_views(items: &[TableViewPreset]) -> Result<(), AppError> {
    let path = data_dir()?.join(SAVED_VIEWS_FILE);
    save_saved_views_to(&path, items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::Environment;

    #[test]
    fn round_trip_connections_without_password() {
        let dir = std::env::temp_dir().join(format!("latch-store-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("connections.json");

        let sample = vec![ConnectionConfig {
            id: "c1".into(),
            name: "toko_lokal".into(),
            kind: crate::driver::DbKind::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "toko_db".into(),
            username: "postgres".into(),
            environment: Environment::Local,
            ssl_mode: crate::driver::SslMode::VerifyFull,
            ssl_ca_cert: "/etc/ssl/cert.pem".into(),
        }];

        save_connections_to(&path, &sample).expect("save");
        let raw = fs::read_to_string(&path).expect("read raw");
        assert!(!raw.contains("password"));

        let loaded = load_connections_from(&path).expect("load");
        assert_eq!(loaded, sample);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_returns_empty_list() {
        let path = std::env::temp_dir().join(format!("latch-missing-{}.json", uuid::Uuid::new_v4()));
        let loaded = load_connections_from(&path).expect("load missing");
        assert!(loaded.is_empty());
    }

    #[test]
    fn round_trip_query_history() {
        let dir =
            std::env::temp_dir().join(format!("latch-history-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("history.json");
        let sample = vec![
            "SELECT * FROM orders LIMIT 100".to_string(),
            "SELECT count(*) FROM products".to_string(),
        ];

        save_history_to(&path, &sample).expect("save history");
        let loaded = load_history_from(&path).expect("load history");
        assert_eq!(loaded, sample);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip_saved_queries() {
        let dir =
            std::env::temp_dir().join(format!("latch-saved-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("saved_queries.json");
        let sample = vec![
            ("Top Orders".to_string(), "SELECT * FROM orders LIMIT 10;".to_string()),
            ("User Count".to_string(), "SELECT COUNT(*) FROM users;".to_string()),
        ];

        save_saved_queries_to(&path, &sample).expect("save bookmarks");
        let loaded = load_saved_queries_from(&path).expect("load bookmarks");
        assert_eq!(loaded, sample);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip_settings_and_fallback() {
        let dir =
            std::env::temp_dir().join(format!("latch-settings-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");

        // Missing file falls back to defaults (en / neo / compact).
        assert_eq!(load_settings_from(&path), AppSettings::default());

        let custom = AppSettings {
            language: Language::Id,
            theme: ThemeMode::Clean,
            density: DensityMode::Comfortable,
            vibrancy: true,
            mask_rules: vec![MaskRule {
                pattern: "*custom*".into(),
                strategy: crate::masking::MaskStrategy::HashPreview,
                enabled: true,
            }],
            mask_on_production: true,
            mask_exports: false,
        };
        save_settings_to(&path, &custom).expect("save settings");
        assert_eq!(load_settings_from(&path), custom);

        // Legacy JSON without masking fields deserializes cleanly with defaults.
        fs::write(
            &path,
            r#"{"language":"en","theme":"clean","density":"compact","vibrancy":false}"#,
        )
        .expect("write legacy");
        let legacy = load_settings_from(&path);
        assert_eq!(legacy.theme, ThemeMode::Clean);
        assert_eq!(legacy.mask_rules, default_mask_rules());
        assert!(!legacy.mask_on_production);
        assert!(legacy.mask_exports);

        // Corrupt JSON also falls back gracefully.
        fs::write(&path, "{not valid json").expect("write corrupt");
        assert_eq!(load_settings_from(&path), AppSettings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip_workspaces_and_fallback() {
        let dir =
            std::env::temp_dir().join(format!("latch-ws-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("workspaces.json");

        assert!(load_workspaces_from(&path).is_empty());

        let mut map = std::collections::HashMap::new();
        map.insert(
            "conn-1".to_string(),
            WorkspaceSnapshot {
                sql_tabs: vec![
                    PersistedSqlTab {
                        id: 1,
                        title: "payout-check".into(),
                        sql: "SELECT * FROM payouts LIMIT 50;".into(),
                    },
                    PersistedSqlTab {
                        id: 2,
                        title: "Query 2".into(),
                        sql: "SELECT COUNT(*) FROM users;".into(),
                    },
                ],
                active_sql_tab_id: 2,
                next_sql_tab_id: 3,
                open_tabs: vec!["payouts".into(), "users".into()],
                active_table: "users".into(),
            },
        );

        save_workspaces_to(&path, &map).expect("save workspaces");
        assert_eq!(load_workspaces_from(&path), map);

        // Corrupt JSON falls back gracefully without panicking.
        fs::write(&path, "{corrupt").expect("write corrupt");
        assert!(load_workspaces_from(&path).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_workspaces_caps_oversized_sql_on_utf8_boundary() {
        let dir =
            std::env::temp_dir().join(format!("latch-ws-cap-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("workspaces.json");

        // Multi-byte UTF-8 char (4 bytes each) exceeding MAX_PERSISTED_SQL_BYTES.
        let oversized = "🚀".repeat(MAX_PERSISTED_SQL_BYTES / 4 + 10);
        assert!(oversized.len() > MAX_PERSISTED_SQL_BYTES);

        let mut map = std::collections::HashMap::new();
        map.insert(
            "conn-utf8".to_string(),
            WorkspaceSnapshot {
                sql_tabs: vec![PersistedSqlTab {
                    id: 1,
                    title: "Big".into(),
                    sql: oversized,
                }],
                active_sql_tab_id: 1,
                next_sql_tab_id: 2,
                open_tabs: Vec::new(),
                active_table: String::new(),
            },
        );

        save_workspaces_to(&path, &map).expect("save capped workspace");
        let loaded = load_workspaces_from(&path);
        let saved_sql = &loaded["conn-utf8"].sql_tabs[0].sql;
        assert!(saved_sql.len() <= MAX_PERSISTED_SQL_BYTES);
        assert!(saved_sql.is_char_boundary(saved_sql.len()));
        assert!(saved_sql.chars().all(|c| c == '🚀'));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip_saved_views_and_corrupt_fallback() {
        let dir = std::env::temp_dir().join(format!("latch-views-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("saved_views.json");
        let sample = vec![TableViewPreset {
            id: "v1".into(),
            name: "Paid Orders".into(),
            connection_id: "c1".into(),
            schema: "public".into(),
            table: "orders".into(),
            raw_where: Some("status = 'paid'".into()),
            sort_column: Some("created_at".into()),
            sort_desc: true,
            hidden_columns: vec!["metadata".into()],
            page_size: 50,
        }];
        save_saved_views_to(&path, &sample).expect("save views");
        assert_eq!(load_saved_views_from(&path), sample);

        fs::write(&path, "{broken").expect("write broken");
        assert!(load_saved_views_from(&path).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
