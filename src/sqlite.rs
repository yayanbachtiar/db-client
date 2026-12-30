use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;
use sqlx::sqlite::{SqliteArguments, SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Column, Row, SqlitePool, TypeInfo, ValueRef};

use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, QueryResult, RowChange,
    TableInfo, TablePageRequest, quote_ident,
};
use crate::error::AppError;
use crate::postgres::ConnectionTestResult;
use crate::query_builder::{build_change_statement_for, build_table_page_sql_for};

#[derive(Clone)]
pub struct SqliteDriver {
    pool: SqlitePool,
    read_only: bool,
    write_unlocked: Arc<AtomicBool>,
}

impl SqliteDriver {
    pub fn set_write_unlocked(&self, unlocked: bool) {
        self.write_unlocked.store(unlocked, Ordering::Relaxed);
    }

    fn is_effectively_read_only(&self) -> bool {
        self.read_only && !self.write_unlocked.load(Ordering::Relaxed)
    }

    fn build_options(config: &ConnectionConfig) -> Result<SqliteConnectOptions, AppError> {
        let raw = config.database.trim();
        if raw.is_empty() {
            return Err(AppError::Validation(
                "Path file SQLite tidak boleh kosong (contoh: ./app.db atau :memory:)".into(),
            ));
        }

        let opts = if raw == ":memory:" {
            SqliteConnectOptions::from_str("sqlite::memory:")
        } else if raw.starts_with("sqlite:") {
            SqliteConnectOptions::from_str(raw)
        } else {
            let expanded = if let Some(rest) = raw.strip_prefix("~/") {
                if let Some(home) = std::env::var_os("HOME") {
                    std::path::PathBuf::from(home)
                        .join(rest)
                        .to_string_lossy()
                        .to_string()
                } else {
                    raw.to_string()
                }
            } else {
                raw.to_string()
            };
            Ok(SqliteConnectOptions::new()
                .filename(expanded)
                .create_if_missing(false))
        }
        .map_err(|e| AppError::Database(format!("Path SQLite tidak valid: {e}")))?;

        Ok(opts.busy_timeout(Duration::from_secs(5)))
    }

    pub async fn test_connection(
        config: &ConnectionConfig,
        _password: &str,
    ) -> Result<ConnectionTestResult, AppError> {
        let opts = Self::build_options(config)?;
        let start = Instant::now();
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(opts)
            .await
            .map_err(|e| AppError::Database(format!("Gagal membuka SQLite: {e}")))?;

        let version: String = sqlx::query_scalar("SELECT sqlite_version()")
            .fetch_one(&pool)
            .await
            .map_err(|e| AppError::Database(format!("Gagal membaca versi SQLite: {e}")))?;
        let latency_ms = start.elapsed().as_millis() as u64;
        pool.close().await;

        Ok(ConnectionTestResult {
            server_version: format!("SQLite {version}"),
            latency_ms,
        })
    }

    pub async fn connect(config: &ConnectionConfig, _password: &str) -> Result<Self, AppError> {
        let opts = Self::build_options(config)?;
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(opts)
            .await
            .map_err(|e| AppError::Database(format!("Gagal membuka SQLite: {e}")))?;

        Ok(Self {
            pool,
            read_only: config.environment.is_read_only(),
            write_unlocked: Arc::new(AtomicBool::new(false)),
        })
    }

    pub async fn list_columns(&self, _schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        let q_name = quote_ident(table);
        let pragma_sql = format!("PRAGMA table_info({q_name})");
        let rows = sqlx::query(AssertSqlSafe(pragma_sql))
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Database(format!("Gagal membaca kolom tabel {table}: {e}")))?;

        let cols = rows
            .into_iter()
            .map(|r| {
                let name: String = r.try_get("name").unwrap_or_default();
                let data_type: String = r.try_get("type").unwrap_or_else(|_| "TEXT".into());
                let pk: i64 = r.try_get("pk").unwrap_or(0);
                ColumnInfo {
                    name,
                    is_numeric: is_numeric_sqlite_type(&data_type),
                    data_type,
                    is_primary_key: pk > 0,
                }
            })
            .collect();
        Ok(cols)
    }

    pub async fn fetch_table_page(&self, req: &TablePageRequest) -> Result<QueryResult, AppError> {
        let built = build_table_page_sql_for(DbKind::Sqlite, req)?;
        let start = Instant::now();
        let mut q = sqlx::query(AssertSqlSafe(built.sql));
        for p in built.filter_params {
            q = bind_json(q, p);
        }
        q = q.bind(built.limit).bind(built.offset);
        let rows = q
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Database(format!("Query gagal: {e}")))?;
        let execution_ms = start.elapsed().as_millis() as u64;

        let mut result = rows_to_query_result(&rows, execution_ms);
        if let Ok(meta_cols) = self.list_columns(&req.schema, &req.table).await {
            for col in &mut result.columns {
                if let Some(m) = meta_cols.iter().find(|mc| mc.name == col.name) {
                    col.is_primary_key = m.is_primary_key;
                    col.is_numeric = m.is_numeric;
                    if col.data_type.is_empty() {
                        col.data_type = m.data_type.clone();
                    }
                }
            }
        }
        Ok(result)
    }
}

fn is_numeric_sqlite_type(type_name: &str) -> bool {
    let t = type_name.to_ascii_uppercase();
    t.contains("INT")
        || t.contains("REAL")
        || t.contains("FLOA")
        || t.contains("DOUB")
        || t.contains("NUM")
        || t.contains("DEC")
}

fn decode_sqlite_cell(row: &SqliteRow, idx: usize) -> Value {
    let Ok(val_ref) = row.try_get_raw(idx) else {
        return Value::Null;
    };
    if val_ref.is_null() {
        return Value::Null;
    }

    let type_name = val_ref.type_info().name().to_ascii_uppercase();
    match type_name.as_str() {
        "INTEGER" | "INT" | "BIGINT" | "SMALLINT" | "TINYINT" => {
            if let Ok(n) = row.try_get::<i64, _>(idx) {
                return Value::Number(n.into());
            }
        }
        "REAL" | "FLOAT" | "DOUBLE" => {
            if let Ok(f) = row.try_get::<f64, _>(idx)
                && let Some(num) = serde_json::Number::from_f64(f)
            {
                return Value::Number(num);
            }
        }
        "BOOLEAN" | "BOOL" => {
            if let Ok(b) = row.try_get::<bool, _>(idx) {
                return Value::Bool(b);
            }
        }
        "BLOB" => {
            if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
                let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                return Value::String(format!("\\x{hex}"));
            }
        }
        _ => {}
    }

    // Fallback order covers SQLite dynamic typing cleanly.
    if let Ok(s) = row.try_get::<String, _>(idx) {
        return Value::String(s);
    }
    if let Ok(n) = row.try_get::<i64, _>(idx) {
        return Value::Number(n.into());
    }
    if let Ok(f) = row.try_get::<f64, _>(idx)
        && let Some(num) = serde_json::Number::from_f64(f)
    {
        return Value::Number(num);
    }
    if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        return Value::String(format!("\\x{hex}"));
    }
    Value::Null
}

fn rows_to_query_result(rows: &[SqliteRow], execution_ms: u64) -> QueryResult {
    let columns: Vec<ColumnInfo> = rows
        .first()
        .map(|first| {
            first
                .columns()
                .iter()
                .map(|c| {
                    let dt = c.type_info().name().to_string();
                    ColumnInfo {
                        name: c.name().to_string(),
                        is_numeric: is_numeric_sqlite_type(&dt),
                        data_type: dt,
                        is_primary_key: false,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let out_rows: Vec<Vec<Value>> = rows
        .iter()
        .map(|r| (0..columns.len()).map(|i| decode_sqlite_cell(r, i)).collect())
        .collect();
    let row_count = out_rows.len();

    QueryResult {
        columns,
        rows: out_rows,
        row_count,
        execution_ms,
    }
}

fn bind_json<'q>(
    q: sqlx::query::Query<'q, sqlx::Sqlite, SqliteArguments>,
    val: Value,
) -> sqlx::query::Query<'q, sqlx::Sqlite, SqliteArguments> {
    match val {
        Value::Null => q.bind(Option::<String>::None),
        Value::Bool(b) => q.bind(b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                q.bind(i)
            } else if let Some(f) = n.as_f64() {
                q.bind(f)
            } else {
                q.bind(n.to_string())
            }
        }
        Value::String(s) => q.bind(s),
        other => q.bind(other.to_string()),
    }
}

#[async_trait]
impl DbDriver for SqliteDriver {
    async fn connect(config: &ConnectionConfig, password: &str) -> Result<Self, AppError> {
        Self::connect(config, password).await
    }

    async fn list_tables(&self) -> Result<Vec<TableInfo>, AppError> {
        let rows = sqlx::query(
            "SELECT name FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(format!("Gagal membaca daftar tabel SQLite: {e}")))?;

        let mut tables = Vec::with_capacity(rows.len());
        for row in rows {
            let name: String = row.try_get(0).unwrap_or_default();
            let q_name = quote_ident(&name);
            let pragma_sql = format!("PRAGMA table_info({q_name})");
            let col_rows = sqlx::query(AssertSqlSafe(pragma_sql))
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
            let has_pk = col_rows
                .iter()
                .any(|c| c.try_get::<i64, _>("pk").unwrap_or(0) > 0);
            let count_sql = format!("SELECT COUNT(*) FROM {q_name}");
            let estimated_rows: i64 = sqlx::query_scalar(AssertSqlSafe(count_sql))
                .fetch_one(&self.pool)
                .await
                .unwrap_or(0);
            tables.push(TableInfo {
                schema: "main".to_string(),
                name,
                estimated_rows,
                has_primary_key: has_pk,
            });
        }
        Ok(tables)
    }

    async fn query(&self, sql: &str) -> Result<QueryResult, AppError> {
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("SQL query tidak boleh kosong".into()));
        }
        let statements = crate::sql_script::split_statements(trimmed);
        if statements.is_empty() {
            return Err(AppError::Validation("SQL query tidak boleh kosong".into()));
        }
        if self.is_effectively_read_only() {
            for stmt in &statements {
                let head = crate::sql_script::leading_keyword(&stmt.text);
                if !matches!(head.as_str(), "SELECT" | "WITH" | "EXPLAIN" | "PRAGMA") {
                    return Err(AppError::ReadOnlyConnection);
                }
            }
        }
        let start = Instant::now();
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|e| AppError::Database(format!("SQLite error: {e}")))?;

        let mut in_explicit_tx = false;
        let mut last_rows_result: Option<QueryResult> = None;
        let mut summary_rows: Vec<Vec<Value>> = Vec::new();
        let is_multi = statements.len() > 1;

        for (idx, stmt) in statements.iter().enumerate() {
            let kw = crate::sql_script::leading_keyword(&stmt.text);
            let is_tx_start = crate::sql_script::is_transaction_start(&stmt.text);
            let is_tx_end = crate::sql_script::is_transaction_end(&stmt.text);
            let upper = stmt.text.to_ascii_uppercase();
            let expects_rows = matches!(
                kw.as_str(),
                "SELECT" | "WITH" | "EXPLAIN" | "PRAGMA" | "VALUES"
            ) || upper.contains("RETURNING");

            let exec_res = if expects_rows {
                match sqlx::query(AssertSqlSafe(stmt.text.as_str()))
                    .fetch_all(&mut *conn)
                    .await
                {
                    Ok(rows) => {
                        let res = rows_to_query_result(&rows, 0);
                        let count = res.row_count;
                        last_rows_result = Some(res);
                        summary_rows.push(vec![
                            Value::Number((idx as u64 + 1).into()),
                            Value::String(crate::sql_script::statement_preview(&stmt.text, 56)),
                            Value::String("OK".into()),
                            Value::Number((count as u64).into()),
                        ]);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            } else {
                match sqlx::query(AssertSqlSafe(stmt.text.as_str()))
                    .execute(&mut *conn)
                    .await
                {
                    Ok(done) => {
                        if is_tx_start {
                            in_explicit_tx = true;
                        } else if is_tx_end {
                            in_explicit_tx = false;
                        }
                        summary_rows.push(vec![
                            Value::Number((idx as u64 + 1).into()),
                            Value::String(crate::sql_script::statement_preview(&stmt.text, 56)),
                            Value::String("OK".into()),
                            Value::Number(done.rows_affected().into()),
                        ]);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            };

            if let Err(e) = exec_res {
                if in_explicit_tx {
                    let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                }
                let prefix = if is_multi {
                    format!("Statement #{} ({}) gagal: ", idx + 1, crate::sql_script::leading_keyword(&stmt.text))
                } else {
                    String::new()
                };
                return Err(AppError::Database(format!("SQLite error: {prefix}{e}")));
            }
        }

        let execution_ms = start.elapsed().as_millis() as u64;
        if let Some(mut res) = last_rows_result {
            res.execution_ms = execution_ms;
            Ok(res)
        } else {
            let columns = vec![
                ColumnInfo {
                    name: "#".into(),
                    data_type: "INTEGER".into(),
                    is_primary_key: false,
                    is_numeric: true,
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "TEXT".into(),
                    is_primary_key: false,
                    is_numeric: false,
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "TEXT".into(),
                    is_primary_key: false,
                    is_numeric: false,
                },
                ColumnInfo {
                    name: "affected_rows".into(),
                    data_type: "INTEGER".into(),
                    is_primary_key: false,
                    is_numeric: true,
                },
            ];
            let row_count = summary_rows.len();
            Ok(QueryResult {
                columns,
                rows: summary_rows,
                row_count,
                execution_ms,
            })
        }
    }

    async fn apply_changes(&self, changes: &[RowChange]) -> Result<ApplyChangesResult, AppError> {
        if self.is_effectively_read_only() {
            return Err(AppError::ReadOnlyConnection);
        }
        let statements: Vec<_> = changes
            .iter()
            .map(|c| build_change_statement_for(DbKind::Sqlite, c))
            .collect::<Result<Vec<_>, _>>()?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("Gagal memulai transaksi: {e}")))?;

        let mut affected_rows: u64 = 0;
        let mut preview_sql = Vec::with_capacity(statements.len());
        for stmt in statements {
            preview_sql.push(stmt.preview_sql);
            let mut q = sqlx::query(AssertSqlSafe(stmt.sql));
            for p in stmt.params {
                q = bind_json(q, p);
            }
            let done = q
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(format!("Transaksi rollback: {e}")))?;
            affected_rows += done.rows_affected();
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("Gagal commit transaksi: {e}")))?;

        Ok(ApplyChangesResult {
            affected_rows,
            statements: preview_sql,
        })
    }

    fn set_write_unlocked(&self, unlocked: bool) {
        SqliteDriver::set_write_unlocked(self, unlocked);
    }
}
