use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::driver::ConnectionConfig;
use crate::error::AppError;

const CONNECTIONS_FILE: &str = "connections.json";

/// Returns the app data directory path for storing connection metadata.
pub fn data_dir() -> Result<PathBuf, AppError> {
    let dirs = ProjectDirs::from("com", "yayanbachtiar", "db-client")
        .ok_or_else(|| AppError::Io("Tidak dapat menentukan direktori data aplikasi".into()))?;
    Ok(dirs.data_dir().to_path_buf())
}

/// Loads saved connections from the given path. Returns an empty list if the file doesn't exist.
pub fn load_connections_from(path: &Path) -> Result<Vec<ConnectionConfig>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| AppError::Io(e.to_string()))?;
    let connections: Vec<ConnectionConfig> =
        serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Format metadata rusak: {e}")))?;
    Ok(connections)
}

/// Saves connection metadata (never passwords) to the given path.
pub fn save_connections_to(path: &Path, connections: &[ConnectionConfig]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(connections)
        .map_err(|e| AppError::Io(format!("Gagal serialisasi metadata: {e}")))?;
    fs::write(path, json).map_err(|e| AppError::Io(e.to_string()))
}

const HISTORY_FILE: &str = "history.json";
const SAVED_QUERIES_FILE: &str = "saved_queries.json";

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
        serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Format riwayat rusak: {e}")))?;
    Ok(items)
}

pub fn save_history_to(path: &Path, items: &[String]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| AppError::Io(format!("Gagal serialisasi riwayat: {e}")))?;
    fs::write(path, json).map_err(|e| AppError::Io(e.to_string()))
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
    serde_json::from_str(&raw).map_err(|e| AppError::Io(format!("Format bookmark rusak: {e}")))
}

pub fn save_saved_queries_to(path: &Path, items: &[(String, String)]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| AppError::Io(format!("Gagal serialisasi bookmark: {e}")))?;
    fs::write(path, json).map_err(|e| AppError::Io(e.to_string()))
}

pub fn load_saved_queries() -> Result<Vec<(String, String)>, AppError> {
    let path = data_dir()?.join(SAVED_QUERIES_FILE);
    load_saved_queries_from(&path)
}

pub fn save_saved_queries(items: &[(String, String)]) -> Result<(), AppError> {
    let path = data_dir()?.join(SAVED_QUERIES_FILE);
    save_saved_queries_to(&path, items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::Environment;

    #[test]
    fn round_trip_connections_without_password() {
        let dir = std::env::temp_dir().join(format!("db-client-store-test-{}", uuid::Uuid::new_v4()));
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
        let path = std::env::temp_dir().join(format!("db-client-missing-{}.json", uuid::Uuid::new_v4()));
        let loaded = load_connections_from(&path).expect("load missing");
        assert!(loaded.is_empty());
    }

    #[test]
    fn round_trip_query_history() {
        let dir =
            std::env::temp_dir().join(format!("db-client-history-test-{}", uuid::Uuid::new_v4()));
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
            std::env::temp_dir().join(format!("db-client-saved-test-{}", uuid::Uuid::new_v4()));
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
}
