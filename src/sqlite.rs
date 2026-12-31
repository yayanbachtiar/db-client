use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;
use sqlx::sqlite::{SqliteArguments, SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Column, Row, SqlitePool, TypeInfo, ValueRef};

use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, ForeignKeyInfo, IndexInfo,
    ProcessInfo, QueryResult, RowChange, TableInfo, TableKind, TablePageRequest, TableStructure,
    quote_ident,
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
        let read_only = config.environment.is_read_only();
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if read_only {
                        sqlx::query("PRAGMA query_only = ON;")
                            .execute(&mut *conn)
                            .await?;
                    }
                    Ok(())
                })
            })
            .connect_with(opts)
            .await
            .map_err(|e| AppError::Database(format!("Gagal membuka SQLite: {e}")))?;

        Ok(Self {
            pool,
            read_only,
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
                let notnull: i64 = r.try_get("notnull").unwrap_or(0);
                let default_value: Option<String> = r.try_get("dflt_value").ok().flatten();
                let pk: i64 = r.try_get("pk").unwrap_or(0);
                ColumnInfo {
                    name,
                    is_numeric: is_numeric_sqlite_type(&data_type),
                    data_type,
                    is_primary_key: pk > 0,
                    is_nullable: notnull == 0 && pk == 0,
                    default_value,
                    pk_position: if pk > 0 { u16::try_from(pk).ok() } else { None },
                    comment: None,
                    enum_values: Vec::new(),
                }
            })
            .collect();
        Ok(cols)
    }

    /// Introspects full SQLite table metadata: columns, indexes, foreign keys, and exact `sqlite_master` DDL.
    pub async fn describe_table(&self, schema: &str, table: &str) -> Result<TableStructure, AppError> {
        let columns = self.list_columns(schema, table).await?;

        let master_row: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT type, sql FROM sqlite_master WHERE name = ? AND type IN ('table', 'view') LIMIT 1",
        )
        .bind(table)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (kind, raw_ddl) = match master_row {
            Some((t, sql)) => (
                if t.eq_ignore_ascii_case("view") {
                    TableKind::View
                } else {
                    TableKind::Table
                },
                sql,
            ),
            None => (TableKind::Table, None),
        };

        // Indexes via PRAGMA index_list + PRAGMA index_info.
        let q_name = quote_ident(table);
        let idx_list_sql = format!("PRAGMA index_list({q_name})");
        let idx_rows = sqlx::query(AssertSqlSafe(idx_list_sql))
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut indexes = Vec::new();
        for r in idx_rows {
            let name: String = r.try_get("name").unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let is_unique: i64 = r.try_get("unique").unwrap_or(0);
            let origin: String = r.try_get("origin").unwrap_or_default();
            let q_idx = quote_ident(&name);
            let info_sql = format!("PRAGMA index_info({q_idx})");
            let info_rows = sqlx::query(AssertSqlSafe(info_sql))
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
            let mut cols: Vec<(i64, String)> = info_rows
                .into_iter()
                .filter_map(|ir| {
                    let seq: i64 = ir.try_get("seqno").unwrap_or(0);
                    let cname: Option<String> = ir.try_get("name").ok().flatten();
                    cname.map(|c| (seq, c))
                })
                .collect();
            cols.sort_by_key(|(seq, _)| *seq);
            let definition: Option<String> = sqlx::query_scalar(
                "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = ? LIMIT 1",
            )
            .bind(&name)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
            indexes.push(IndexInfo {
                name,
                columns: cols.into_iter().map(|(_, c)| c).collect(),
                is_unique: is_unique != 0,
                is_primary: origin == "pk",
                method: "btree".to_string(),
                definition: definition.unwrap_or_default(),
            });
        }
        indexes.sort_by(|a, b| b.is_primary.cmp(&a.is_primary).then(a.name.cmp(&b.name)));

        // Foreign keys via PRAGMA foreign_key_list.
        let fk_sql = format!("PRAGMA foreign_key_list({q_name})");
        let fk_rows = sqlx::query(AssertSqlSafe(fk_sql))
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut fk_map: std::collections::BTreeMap<i64, (ForeignKeyInfo, Vec<(i64, String, String)>)> =
            std::collections::BTreeMap::new();
        for r in fk_rows {
            let id: i64 = r.try_get("id").unwrap_or(0);
            let seq: i64 = r.try_get("seq").unwrap_or(0);
            let ref_table: String = r.try_get("table").unwrap_or_default();
            let from_col: String = r.try_get("from").unwrap_or_default();
            let to_col: String = r.try_get("to").unwrap_or_default();
            let on_update: String = r.try_get("on_update").unwrap_or_else(|_| "NO ACTION".into());
            let on_delete: String = r.try_get("on_delete").unwrap_or_else(|_| "NO ACTION".into());
            let entry = fk_map.entry(id).or_insert_with(|| {
                (
                    ForeignKeyInfo {
                        name: format!("fk_{table}_{id}"),
                        columns: Vec::new(),
                        ref_schema: schema.to_string(),
                        ref_table,
                        ref_columns: Vec::new(),
                        on_update,
                        on_delete,
                    },
                    Vec::new(),
                )
            });
            entry.1.push((seq, from_col, to_col));
        }
        let foreign_keys: Vec<ForeignKeyInfo> = fk_map
            .into_values()
            .map(|(mut fk, mut parts)| {
                parts.sort_by_key(|(seq, _, _)| *seq);
                fk.columns = parts.iter().map(|(_, f, _)| f.clone()).collect();
                fk.ref_columns = parts.into_iter().map(|(_, _, t)| t).collect();
                fk
            })
            .collect();

        Ok(TableStructure {
            schema: schema.to_string(),
            table: table.to_string(),
            kind,
            columns,
            indexes,
            foreign_keys,
            checks: Vec::new(),
            raw_ddl,
        })
    }

    /// SQLite is embedded (no server process list); exposes useful local PRAGMA diagnostics instead.
    pub async fn list_processes(&self) -> Result<Vec<ProcessInfo>, AppError> {
        let mut out = Vec::new();
        let pragmas = [
            "journal_mode",
            "page_count",
            "page_size",
            "freelist_count",
            "foreign_keys",
            "busy_timeout",
        ];
        for (idx, p) in pragmas.iter().enumerate() {
            let sql = format!("PRAGMA {p};");
            let val = match sqlx::query(AssertSqlSafe(sql))
                .fetch_optional(&self.pool)
                .await
            {
                Ok(Some(row)) => decode_sqlite_cell(&row, 0).to_string(),
                _ => "—".to_string(),
            };
            out.push(ProcessInfo {
                id: (idx + 1) as i64,
                user: "local".into(),
                database: "main".into(),
                client_addr: "embedded".into(),
                state: (*p).to_string(),
                duration_ms: 0,
                query: val,
            });
        }
        Ok(out)
    }

    pub async fn cancel_process(&self, _id: i64) -> Result<bool, AppError> {
        Err(AppError::Validation(
            "SQLite is embedded and does not have server sessions to cancel.".into(),
        ))
    }

    pub async fn terminate_process(&self, _id: i64) -> Result<bool, AppError> {
        Err(AppError::Validation(
            "SQLite is embedded and does not have server sessions to terminate.".into(),
        ))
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
                        ..Default::default()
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
            tables.push(TableInfo {
                schema: "main".to_string(),
                name,
                // Avoid O(N) full-table `SELECT COUNT(*)` scans on connect for large SQLite files.
                estimated_rows: 0,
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
                if head == "PRAGMA" {
                    if !is_read_only_sqlite_pragma(&stmt.text) {
                        return Err(AppError::ReadOnlyConnection);
                    }
                } else if !matches!(head.as_str(), "SELECT" | "WITH" | "EXPLAIN") {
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
                    ..Default::default()
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "TEXT".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "TEXT".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "affected_rows".into(),
                    data_type: "INTEGER".into(),
                    is_primary_key: false,
                    is_numeric: true,
                    ..Default::default()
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
            let expects_single = stmt.expects_single_row;
            let done = q
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(format!("Transaksi rollback: {e}")))?;
            let affected = done.rows_affected();
            if expects_single && affected != 1 {
                let _ = tx.rollback().await;
                return Err(AppError::UnexpectedRowCount {
                    expected: 1,
                    actual: affected,
                });
            }
            affected_rows += affected;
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

/// Allows only side-effect-free SQLite `PRAGMA` statements when in read-only mode.
fn is_read_only_sqlite_pragma(stmt_sql: &str) -> bool {
    let trimmed = stmt_sql.trim();
    if trimmed.contains('=') {
        return false;
    }
    let after = trimmed
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .split('(')
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| c == ';' || c == '"' || c == '`' || c == '[' || c == ']')
        .to_ascii_lowercase();
    matches!(
        after.as_str(),
        "table_info"
            | "table_xinfo"
            | "index_list"
            | "index_info"
            | "index_xinfo"
            | "foreign_key_list"
            | "foreign_key_check"
            | "database_list"
            | "compile_options"
            | "integrity_check"
            | "quick_check"
            | "journal_mode"
            | "page_count"
            | "page_size"
            | "freelist_count"
            | "foreign_keys"
            | "busy_timeout"
            | "encoding"
            | "user_version"
            | "schema_version"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    async fn memory_driver() -> SqliteDriver {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite");
        SqliteDriver {
            pool,
            read_only: false,
            write_unlocked: Arc::new(AtomicBool::new(false)),
        }
    }

    #[tokio::test]
    async fn describe_table_returns_composite_pk_defaults_indexes_fks_and_ddl() {
        let driver = memory_driver().await;
        sqlx::query("CREATE TABLE parents (id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE);")
            .execute(&driver.pool)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE items (\
                parent_id INTEGER NOT NULL,\
                seq INTEGER NOT NULL,\
                label TEXT DEFAULT 'untitled',\
                PRIMARY KEY (parent_id, seq),\
                FOREIGN KEY (parent_id) REFERENCES parents(id) ON DELETE CASCADE\
            );",
        )
        .execute(&driver.pool)
        .await
        .unwrap();
        sqlx::query("CREATE INDEX idx_items_label ON items(label);")
            .execute(&driver.pool)
            .await
            .unwrap();

        let st = driver.describe_table("main", "items").await.unwrap();
        assert_eq!(st.kind, TableKind::Table);
        assert_eq!(st.columns.len(), 3);
        assert_eq!(st.columns[0].pk_position, Some(1));
        assert!(!st.columns[0].is_nullable);
        assert_eq!(st.columns[1].pk_position, Some(2));
        assert_eq!(st.columns[2].default_value.as_deref(), Some("'untitled'"));
        assert!(st.columns[2].is_nullable);
        assert!(st.indexes.iter().any(|i| i.name == "idx_items_label" && i.columns == vec!["label"]));
        assert_eq!(st.foreign_keys.len(), 1);
        assert_eq!(st.foreign_keys[0].ref_table, "parents");
        assert_eq!(st.foreign_keys[0].on_delete, "CASCADE");
        assert!(st.raw_ddl.as_deref().unwrap_or("").contains("CREATE TABLE items"));
    }

    #[tokio::test]
    async fn apply_changes_rolls_back_on_unexpected_row_count() {
        let driver = memory_driver().await;
        sqlx::query("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);")
            .execute(&driver.pool)
            .await
            .unwrap();
        let changes = vec![RowChange::Delete {
            schema: "main".into(),
            table: "notes".into(),
            primary_key: vec![("id".into(), json!(999))],
        }];
        let err = driver.apply_changes(&changes).await.unwrap_err();
        assert!(matches!(err, AppError::UnexpectedRowCount { expected: 1, actual: 0 }));
    }

    #[tokio::test]
    async fn read_only_mode_blocks_mutating_pragmas_and_allows_safe_ones() {
        let mut driver = memory_driver().await;
        driver.read_only = true;
        let err = driver.query("PRAGMA user_version = 42;").await.unwrap_err();
        assert!(matches!(err, AppError::ReadOnlyConnection));
        let err2 = driver.query("PRAGMA writable_schema = ON;").await.unwrap_err();
        assert!(matches!(err2, AppError::ReadOnlyConnection));
        assert!(driver.query("PRAGMA table_info('sqlite_master');").await.is_ok());
        assert!(driver.query("PRAGMA journal_mode;").await.is_ok());
    }
}
