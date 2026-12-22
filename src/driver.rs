use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Local,
    Staging,
    Production,
}

impl Environment {
    pub fn is_read_only(self) -> bool {
        matches!(self, Self::Production)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Staging => "staging",
            Self::Production => "production",
        }
    }
}

/// Connection metadata persisted in the app data directory.
/// Passwords live exclusively in the OS keychain and are never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub environment: Environment,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableInfo {
    pub schema: String,
    pub name: String,
    pub estimated_rows: i64,
    pub has_primary_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub is_primary_key: bool,
    pub is_numeric: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResult {
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<Vec<Value>>,
    pub row_count: usize,
    pub execution_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RowChange {
    Update {
        schema: String,
        table: String,
        primary_key: Vec<(String, Value)>,
        updates: Vec<(String, Value)>,
    },
    Delete {
        schema: String,
        table: String,
        primary_key: Vec<(String, Value)>,
    },
    Insert {
        schema: String,
        table: String,
        values: Vec<(String, Value)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    pub fn as_sql(self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableFilter {
    pub column: String,
    pub operator: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TablePageRequest {
    pub schema: String,
    pub table: String,
    pub filters: Vec<TableFilter>,
    pub sort_column: Option<String>,
    pub sort_direction: SortDirection,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyChangesResult {
    pub affected_rows: u64,
    pub statements: Vec<String>,
}

/// Unified database driver trait. PostgreSQL is the first implementation.
#[async_trait]
pub trait DbDriver: Send + Sync {
    async fn connect(config: &ConnectionConfig, password: &str) -> Result<Self, AppError>
    where
        Self: Sized;

    async fn list_tables(&self) -> Result<Vec<TableInfo>, AppError>;

    async fn query(&self, sql: &str) -> Result<QueryResult, AppError>;

    async fn apply_changes(&self, changes: &[RowChange]) -> Result<ApplyChangesResult, AppError>;
}

/// Quotes a PostgreSQL identifier safely by doubling embedded double quotes.
pub fn quote_ident(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_is_read_only() {
        assert!(Environment::Production.is_read_only());
        assert!(!Environment::Local.is_read_only());
        assert!(!Environment::Staging.is_read_only());
    }

    #[test]
    fn quote_ident_escapes_double_quotes() {
        assert_eq!(quote_ident("orders"), "\"orders\"");
        assert_eq!(quote_ident("weird\"name"), "\"weird\"\"name\"");
    }

    #[test]
    fn connection_config_has_no_password_field_in_json() {
        let cfg = ConnectionConfig {
            id: "1".into(),
            name: "toko_lokal".into(),
            host: "localhost".into(),
            port: 5432,
            database: "toko".into(),
            username: "postgres".into(),
            environment: Environment::Local,
        };
        let json = serde_json::to_value(&cfg).expect("serialize config");
        assert!(json.get("password").is_none());
    }
}
