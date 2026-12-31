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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DbKind {
    #[default]
    Postgres,
    Mysql,
    Sqlite,
}

impl DbKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Postgres => "PostgreSQL",
            Self::Mysql => "MySQL",
            Self::Sqlite => "SQLite",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::Mysql => 3306,
            Self::Sqlite => 0,
        }
    }

    pub fn default_username(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "root",
            Self::Sqlite => "",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
    VerifyCa,
    VerifyFull,
}

impl SslMode {
    pub const ALL: [Self; 5] = [
        Self::Disable,
        Self::Prefer,
        Self::Require,
        Self::VerifyCa,
        Self::VerifyFull,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Disable => "Disable",
            Self::Prefer => "Prefer",
            Self::Require => "Require",
            Self::VerifyCa => "Verify CA",
            Self::VerifyFull => "Verify Full",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Disable => "No TLS (localhost / private network only)",
            Self::Prefer => "Use TLS if server supports it, otherwise plain",
            Self::Require => "Require TLS (skip certificate verification)",
            Self::VerifyCa => "Require TLS and verify certificate authority",
            Self::VerifyFull => "Require TLS, verify CA and server hostname",
        }
    }

    pub fn from_url_param(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "disable" | "disabled" => Some(Self::Disable),
            "allow" | "prefer" | "preferred" => Some(Self::Prefer),
            "require" | "required" => Some(Self::Require),
            "verify-ca" | "verify_ca" => Some(Self::VerifyCa),
            "verify-full" | "verify_full" | "verify-identity" | "verify_identity" => {
                Some(Self::VerifyFull)
            }
            _ => None,
        }
    }
}

/// Connection metadata persisted in the app data directory.
/// Passwords live exclusively in the OS keychain and are never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: DbKind,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub environment: Environment,
    #[serde(default)]
    pub ssl_mode: SslMode,
    #[serde(default)]
    pub ssl_ca_cert: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableInfo {
    pub schema: String,
    pub name: String,
    pub estimated_rows: i64,
    pub has_primary_key: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub is_primary_key: bool,
    pub is_numeric: bool,
    #[serde(default = "default_true")]
    pub is_nullable: bool,
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub pk_position: Option<u16>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub enum_values: Vec<String>,
}

impl Default for ColumnInfo {
    fn default() -> Self {
        Self {
            name: String::new(),
            data_type: String::new(),
            is_primary_key: false,
            is_numeric: false,
            is_nullable: true,
            default_value: None,
            pk_position: None,
            comment: None,
            enum_values: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableKind {
    #[default]
    Table,
    View,
    MaterializedView,
    PartitionedTable,
}

impl TableKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "TABLE",
            Self::View => "VIEW",
            Self::MaterializedView => "MATVIEW",
            Self::PartitionedTable => "PARTITIONED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexInfo {
    pub name: String,
    pub columns: Vec<String>,
    pub is_unique: bool,
    pub is_primary: bool,
    pub method: String,
    #[serde(default)]
    pub definition: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignKeyInfo {
    pub name: String,
    pub columns: Vec<String>,
    pub ref_schema: String,
    pub ref_table: String,
    pub ref_columns: Vec<String>,
    #[serde(default)]
    pub on_update: String,
    #[serde(default)]
    pub on_delete: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckConstraintInfo {
    pub name: String,
    pub expression: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableStructure {
    pub schema: String,
    pub table: String,
    #[serde(default)]
    pub kind: TableKind,
    pub columns: Vec<ColumnInfo>,
    #[serde(default)]
    pub indexes: Vec<IndexInfo>,
    #[serde(default)]
    pub foreign_keys: Vec<ForeignKeyInfo>,
    #[serde(default)]
    pub checks: Vec<CheckConstraintInfo>,
    #[serde(default)]
    pub raw_ddl: Option<String>,
}

/// Active database session / process entry (PostgreSQL `pg_stat_activity`, MySQL `PROCESSLIST`, or SQLite PRAGMA info).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub id: i64,
    pub user: String,
    pub database: String,
    #[serde(default)]
    pub client_addr: String,
    pub state: String,
    #[serde(default)]
    pub duration_ms: i64,
    pub query: String,
}

/// Builds a quoted, dialect-accurate `CREATE [UNIQUE] INDEX` SQL statement.
pub fn build_create_index_sql(
    kind: DbKind,
    schema: &str,
    table: &str,
    index_name: &str,
    columns: &[String],
    is_unique: bool,
) -> Result<String, AppError> {
    if table.trim().is_empty() {
        return Err(AppError::Validation("Table name cannot be empty".into()));
    }
    let clean_cols: Vec<String> = columns
        .iter()
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .map(|c| c.to_string())
        .collect();
    if clean_cols.is_empty() {
        return Err(AppError::Validation("Select at least one column for the index".into()));
    }
    let default_name = format!(
        "{}_{}_{}",
        if is_unique { "uniq" } else { "idx" },
        table.trim(),
        clean_cols.join("_")
    );
    let final_name = if index_name.trim().is_empty() {
        default_name.as_str()
    } else {
        index_name.trim()
    };
    let q = |ident: &str| quote_ident_for(kind, ident);
    let unique_kw = if is_unique { "UNIQUE " } else { "" };
    let target = match kind {
        DbKind::Sqlite => q(table.trim()),
        _ => {
            if schema.trim().is_empty() {
                q(table.trim())
            } else {
                format!("{}.{}", q(schema.trim()), q(table.trim()))
            }
        }
    };
    let cols_sql = clean_cols.iter().map(|c| q(c)).collect::<Vec<_>>().join(", ");
    Ok(format!(
        "CREATE {unique_kw}INDEX {} ON {target} ({cols_sql});",
        q(final_name)
    ))
}

/// Builds a quoted, dialect-accurate `DROP INDEX` SQL statement.
pub fn build_drop_index_sql(
    kind: DbKind,
    schema: &str,
    table: &str,
    index_name: &str,
) -> Result<String, AppError> {
    let idx = index_name.trim();
    if idx.is_empty() {
        return Err(AppError::Validation("Index name cannot be empty".into()));
    }
    let q = |ident: &str| quote_ident_for(kind, ident);
    match kind {
        DbKind::Postgres => {
            if schema.trim().is_empty() {
                Ok(format!("DROP INDEX {};", q(idx)))
            } else {
                Ok(format!("DROP INDEX {}.{};", q(schema.trim()), q(idx)))
            }
        }
        DbKind::Mysql => {
            if table.trim().is_empty() {
                return Err(AppError::Validation("Table name is required to drop a MySQL index".into()));
            }
            let target = if schema.trim().is_empty() {
                q(table.trim())
            } else {
                format!("{}.{}", q(schema.trim()), q(table.trim()))
            };
            Ok(format!("DROP INDEX {} ON {target};", q(idx)))
        }
        DbKind::Sqlite => Ok(format!("DROP INDEX {};", q(idx))),
    }
}

/// Returns `true` for unambiguous boolean column types across engines.
/// Intentionally excludes MySQL `tinyint(1)` which is also used for small integers.
pub fn is_boolean_type(kind: DbKind, data_type: &str) -> bool {
    let dt = data_type.trim().to_ascii_lowercase();
    match kind {
        DbKind::Postgres => matches!(dt.as_str(), "bool" | "boolean"),
        DbKind::Mysql => matches!(dt.as_str(), "bool" | "boolean"),
        DbKind::Sqlite => matches!(dt.as_str(), "bool" | "boolean"),
    }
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
    #[serde(default)]
    pub is_numeric: bool,
    #[serde(default)]
    pub data_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TablePageRequest {
    pub schema: String,
    pub table: String,
    pub filters: Vec<TableFilter>,
    #[serde(default)]
    pub raw_where: Option<String>,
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

    /// Temporarily overrides read-only protection on a `production` connection for this session.
    fn set_write_unlocked(&self, _unlocked: bool) {}
}

/// Quotes a PostgreSQL identifier safely by doubling embedded double quotes.
pub fn quote_ident(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

/// Quotes a MySQL identifier safely using backticks and doubling embedded backticks.
pub fn quote_ident_mysql(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

/// Quotes an identifier according to the database engine's syntax.
pub fn quote_ident_for(kind: DbKind, identifier: &str) -> String {
    match kind {
        DbKind::Postgres | DbKind::Sqlite => quote_ident(identifier),
        DbKind::Mysql => quote_ident_mysql(identifier),
    }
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
    fn quote_ident_mysql_escapes_backticks() {
        assert_eq!(quote_ident_mysql("orders"), "`orders`");
        assert_eq!(quote_ident_mysql("weird`name"), "`weird``name`");
        assert_eq!(quote_ident_for(DbKind::Mysql, "orders"), "`orders`");
        assert_eq!(quote_ident_for(DbKind::Postgres, "orders"), "\"orders\"");
    }

    #[test]
    fn connection_config_has_no_password_field_in_json() {
        let cfg = ConnectionConfig {
            id: "1".into(),
            name: "toko_lokal".into(),
            kind: DbKind::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "toko".into(),
            username: "postgres".into(),
            environment: Environment::Local,
            ssl_mode: SslMode::Prefer,
            ssl_ca_cert: String::new(),
        };
        let json = serde_json::to_value(&cfg).expect("serialize config");
        assert!(json.get("password").is_none());
    }

    #[test]
    fn connection_config_defaults_missing_kind_to_postgres() {
        let raw = r#"{
            "id": "legacy",
            "name": "old_pg",
            "host": "localhost",
            "port": 5432,
            "database": "toko",
            "username": "postgres",
            "environment": "local"
        }"#;
        let cfg: ConnectionConfig = serde_json::from_str(raw).expect("deserialize legacy config");
        assert_eq!(cfg.kind, DbKind::Postgres);
        assert_eq!(cfg.ssl_mode, SslMode::Prefer);
        assert!(cfg.ssl_ca_cert.is_empty());
    }

    #[test]
    fn ssl_mode_parses_url_variants() {
        assert_eq!(SslMode::from_url_param("disable"), Some(SslMode::Disable));
        assert_eq!(SslMode::from_url_param("PREFERRED"), Some(SslMode::Prefer));
        assert_eq!(SslMode::from_url_param("require"), Some(SslMode::Require));
        assert_eq!(SslMode::from_url_param("verify-ca"), Some(SslMode::VerifyCa));
        assert_eq!(
            SslMode::from_url_param("verify_full"),
            Some(SslMode::VerifyFull)
        );
        assert_eq!(
            SslMode::from_url_param("verify-identity"),
            Some(SslMode::VerifyFull)
        );
        assert_eq!(SslMode::from_url_param("bogus"), None);
    }

    #[test]
    fn boolean_type_detection_excludes_mysql_tinyint() {
        assert!(is_boolean_type(DbKind::Postgres, "boolean"));
        assert!(is_boolean_type(DbKind::Postgres, "BOOL"));
        assert!(is_boolean_type(DbKind::Mysql, "boolean"));
        assert!(!is_boolean_type(DbKind::Mysql, "tinyint(1)"));
        assert!(is_boolean_type(DbKind::Sqlite, "BOOLEAN"));
        assert!(!is_boolean_type(DbKind::Sqlite, "INTEGER"));
    }

    #[test]
    fn column_info_deserializes_legacy_shape() {
        let raw = r#"{"name":"id","data_type":"integer","is_primary_key":true,"is_numeric":true}"#;
        let col: ColumnInfo = serde_json::from_str(raw).expect("legacy ColumnInfo");
        assert!(col.is_nullable);
        assert!(col.default_value.is_none());
        assert!(col.pk_position.is_none());
        assert!(col.enum_values.is_empty());
    }

    #[test]
    fn builds_create_and_drop_index_sql_per_dialect() {
        assert_eq!(
            build_create_index_sql(
                DbKind::Postgres,
                "public",
                "orders",
                "",
                &["user_id".into(), "status".into()],
                false
            )
            .unwrap(),
            "CREATE INDEX \"idx_orders_user_id_status\" ON \"public\".\"orders\" (\"user_id\", \"status\");"
        );
        assert_eq!(
            build_create_index_sql(
                DbKind::Mysql,
                "shop",
                "users",
                "uniq_email",
                &["email".into()],
                true
            )
            .unwrap(),
            "CREATE UNIQUE INDEX `uniq_email` ON `shop`.`users` (`email`);"
        );
        assert_eq!(
            build_create_index_sql(
                DbKind::Sqlite,
                "main",
                "items",
                "idx_code",
                &["code".into()],
                false
            )
            .unwrap(),
            "CREATE INDEX \"idx_code\" ON \"items\" (\"code\");"
        );
        assert_eq!(
            build_drop_index_sql(DbKind::Postgres, "public", "orders", "idx_x").unwrap(),
            "DROP INDEX \"public\".\"idx_x\";"
        );
        assert_eq!(
            build_drop_index_sql(DbKind::Mysql, "shop", "orders", "idx_x").unwrap(),
            "DROP INDEX `idx_x` ON `shop`.`orders`;"
        );
        assert_eq!(
            build_drop_index_sql(DbKind::Sqlite, "main", "orders", "idx_x").unwrap(),
            "DROP INDEX \"idx_x\";"
        );
        assert!(build_create_index_sql(DbKind::Postgres, "public", "orders", "x", &[], false).is_err());
    }
}
