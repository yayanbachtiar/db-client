use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions, MySqlSslMode};
use sqlx::{Column, ConnectOptions, Connection, Executor, MySqlPool, Row, TypeInfo};

use crate::decode::decode_mysql_row;
use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, Environment,
    ForeignKeyInfo, IndexInfo, ProcessInfo, QueryResult, RowChange, SslMode, TableInfo, TableKind,
    TablePageRequest, TableStructure,
};
use crate::error::AppError;
use crate::postgres::{ConnectionTestResult, validate_config};
use crate::query_builder::{build_change_statement_for, build_table_page_sql_for};

#[derive(Debug, Clone)]
pub struct MysqlDriver {
    pool: MySqlPool,
    environment: Environment,
    write_unlocked: Arc<AtomicBool>,
}

impl MysqlDriver {
    pub fn environment(&self) -> Environment {
        self.environment
    }

    pub fn is_write_unlocked(&self) -> bool {
        self.write_unlocked.load(Ordering::Relaxed)
    }

    pub fn pool(&self) -> &MySqlPool {
        &self.pool
    }

    pub fn build_options(config: &ConnectionConfig, password: &str) -> MySqlConnectOptions {
        let ssl_mode = match config.ssl_mode {
            SslMode::Disable => MySqlSslMode::Disabled,
            SslMode::Prefer => MySqlSslMode::Preferred,
            SslMode::Require => MySqlSslMode::Required,
            SslMode::VerifyCa => MySqlSslMode::VerifyCa,
            SslMode::VerifyFull => MySqlSslMode::VerifyIdentity,
        };
        let mut opts = MySqlConnectOptions::new()
            .host(&config.host)
            .port(config.port)
            .database(&config.database)
            .username(&config.username)
            .password(password)
            .ssl_mode(ssl_mode)
            .disable_statement_logging();
        let ca = config.ssl_ca_cert.trim();
        if !ca.is_empty() {
            opts = opts.ssl_ca(ca);
        }
        opts
    }

    /// Tests connectivity by opening a short-lived MySQL connection and querying `VERSION()`.
    pub async fn test_connection(
        config: &ConnectionConfig,
        password: &str,
    ) -> Result<ConnectionTestResult, AppError> {
        validate_config(config)?;
        let start = Instant::now();
        let options = Self::build_options(config, password);
        let mut conn = tokio::time::timeout(Duration::from_secs(5), options.connect())
            .await
            .map_err(|_| AppError::Database("Koneksi timeout setelah 5 detik".into()))?
            .map_err(|e| AppError::Database(e.to_string()))?;

        if config.environment.is_read_only() {
            conn.execute("SET SESSION TRANSACTION READ ONLY")
                .await
                .map_err(|e| AppError::Database(e.to_string()))?;
        }

        let version: String = sqlx::query_scalar("SELECT VERSION()")
            .fetch_one(&mut conn)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let _ = conn.close().await;
        Ok(ConnectionTestResult {
            server_version: version,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    /// Fetches table column metadata including MySQL type, nullability, default, comment, and enum values.
    pub async fn list_columns(&self, schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        let rows: Vec<(String, String, String, String, Option<String>, Option<String>)> =
            sqlx::query_as(
                r#"
                SELECT
                    COLUMN_NAME,
                    COLUMN_TYPE,
                    COLUMN_KEY,
                    IS_NULLABLE,
                    COLUMN_DEFAULT,
                    NULLIF(COLUMN_COMMENT, '')
                FROM information_schema.COLUMNS
                WHERE TABLE_SCHEMA = ?
                  AND TABLE_NAME = ?
                ORDER BY ORDINAL_POSITION ASC
                "#,
            )
            .bind(schema)
            .bind(table)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|(name, data_type, col_key, is_nullable, default_value, comment)| {
                let is_numeric = is_numeric_mysql_type(&data_type);
                let enum_values = parse_mysql_enum_values(&data_type);
                ColumnInfo {
                    name,
                    data_type,
                    is_primary_key: col_key == "PRI",
                    is_numeric,
                    is_nullable: is_nullable.eq_ignore_ascii_case("YES"),
                    default_value,
                    pk_position: None,
                    comment,
                    enum_values,
                }
            })
            .collect())
    }

    /// Introspects full MySQL table metadata: columns (with composite PK order), indexes, FKs, and `SHOW CREATE TABLE`.
    pub async fn describe_table(&self, schema: &str, table: &str) -> Result<TableStructure, AppError> {
        let mut columns = self.list_columns(schema, table).await?;

        let table_type: Option<String> = sqlx::query_scalar(
            r#"
            SELECT TABLE_TYPE
            FROM information_schema.TABLES
            WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
            LIMIT 1
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let kind = match table_type.as_deref() {
            Some("VIEW") => TableKind::View,
            _ => TableKind::Table,
        };

        // Populate exact composite primary key column order.
        let pk_order_rows: Vec<(String, i64)> = sqlx::query_as(
            r#"
            SELECT COLUMN_NAME, ORDINAL_POSITION
            FROM information_schema.KEY_COLUMN_USAGE
            WHERE TABLE_SCHEMA = ?
              AND TABLE_NAME = ?
              AND CONSTRAINT_NAME = 'PRIMARY'
            ORDER BY ORDINAL_POSITION ASC
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        for (pk_col, ord) in pk_order_rows {
            if let Some(col) = columns.iter_mut().find(|c| c.name == pk_col) {
                col.is_primary_key = true;
                col.pk_position = u16::try_from(ord).ok();
            }
        }

        // Indexes via SHOW INDEX.
        let q_schema = crate::driver::quote_ident_mysql(schema);
        let q_table = crate::driver::quote_ident_mysql(table);
        let show_idx_sql = format!("SHOW INDEX FROM {q_schema}.{q_table}");
        let idx_rows = sqlx::query(sqlx::AssertSqlSafe(show_idx_sql.as_str()))
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut idx_map: std::collections::BTreeMap<String, (bool, bool, String, Vec<(i64, String)>)> =
            std::collections::BTreeMap::new();
        for r in idx_rows {
            let key_name: String = r.try_get("Key_name").unwrap_or_default();
            if key_name.is_empty() {
                continue;
            }
            let non_unique: i64 = r.try_get("Non_unique").unwrap_or(1);
            let seq: i64 = r.try_get("Seq_in_index").unwrap_or(0);
            let col_name: String = r.try_get("Column_name").unwrap_or_default();
            let index_type: String = r.try_get("Index_type").unwrap_or_else(|_| "BTREE".into());
            let entry = idx_map
                .entry(key_name.clone())
                .or_insert_with(|| (non_unique == 0, key_name == "PRIMARY", index_type, Vec::new()));
            if !col_name.is_empty() {
                entry.3.push((seq, col_name));
            }
        }
        let mut indexes: Vec<IndexInfo> = idx_map
            .into_iter()
            .map(|(name, (is_unique, is_primary, method, mut cols))| {
                cols.sort_by_key(|(seq, _)| *seq);
                IndexInfo {
                    name,
                    columns: cols.into_iter().map(|(_, c)| c).collect(),
                    is_unique,
                    is_primary,
                    method,
                    definition: String::new(),
                }
            })
            .collect();
        indexes.sort_by(|a, b| b.is_primary.cmp(&a.is_primary).then(a.name.cmp(&b.name)));

        // Foreign keys via information_schema.
        let fk_rows: Vec<(String, String, String, String, String, String, String)> =
            sqlx::query_as(
                r#"
                SELECT
                    kcu.CONSTRAINT_NAME,
                    kcu.COLUMN_NAME,
                    kcu.REFERENCED_TABLE_SCHEMA,
                    kcu.REFERENCED_TABLE_NAME,
                    kcu.REFERENCED_COLUMN_NAME,
                    COALESCE(rc.UPDATE_RULE, 'NO ACTION'),
                    COALESCE(rc.DELETE_RULE, 'NO ACTION')
                FROM information_schema.KEY_COLUMN_USAGE kcu
                LEFT JOIN information_schema.REFERENTIAL_CONSTRAINTS rc
                  ON rc.CONSTRAINT_SCHEMA = kcu.TABLE_SCHEMA
                 AND rc.CONSTRAINT_NAME = kcu.CONSTRAINT_NAME
                 AND rc.TABLE_NAME = kcu.TABLE_NAME
                WHERE kcu.TABLE_SCHEMA = ?
                  AND kcu.TABLE_NAME = ?
                  AND kcu.REFERENCED_TABLE_NAME IS NOT NULL
                ORDER BY kcu.CONSTRAINT_NAME ASC, kcu.ORDINAL_POSITION ASC
                "#,
            )
            .bind(schema)
            .bind(table)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut fk_map: std::collections::BTreeMap<String, ForeignKeyInfo> =
            std::collections::BTreeMap::new();
        for (name, col, ref_schema, ref_table, ref_col, on_update, on_delete) in fk_rows {
            let entry = fk_map.entry(name.clone()).or_insert_with(|| ForeignKeyInfo {
                name,
                columns: Vec::new(),
                ref_schema,
                ref_table,
                ref_columns: Vec::new(),
                on_update,
                on_delete,
            });
            entry.columns.push(col);
            entry.ref_columns.push(ref_col);
        }
        let foreign_keys: Vec<ForeignKeyInfo> = fk_map.into_values().collect();

        // Exact server DDL via SHOW CREATE TABLE (gracefully skipped if denied).
        let show_create_sql = format!("SHOW CREATE TABLE {q_schema}.{q_table}");
        let raw_ddl = sqlx::query(sqlx::AssertSqlSafe(show_create_sql.as_str()))
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .and_then(|row| row.try_get::<String, _>(1).ok());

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

    /// Lists active MySQL sessions from `information_schema.PROCESSLIST`.
    pub async fn list_processes(&self) -> Result<Vec<ProcessInfo>, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT
                ID,
                COALESCE(USER, '') AS usr,
                COALESCE(DB, '') AS db,
                COALESCE(HOST, '') AS host,
                COALESCE(COMMAND, '') AS cmd,
                COALESCE(TIME, 0) AS time_s,
                COALESCE(INFO, '') AS info
            FROM information_schema.PROCESSLIST
            WHERE ID <> CONNECTION_ID()
            ORDER BY (COMMAND <> 'Sleep') DESC, TIME DESC
            LIMIT 200
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let id: u64 = r.try_get("ID").unwrap_or(0);
                let user: String = r.try_get("usr").unwrap_or_default();
                let database: String = r.try_get("db").unwrap_or_default();
                let client_addr: String = r.try_get("host").unwrap_or_default();
                let state: String = r.try_get("cmd").unwrap_or_default();
                let time_s: i64 = r.try_get("time_s").unwrap_or(0);
                let query: String = r.try_get("info").unwrap_or_default();
                ProcessInfo {
                    id: id as i64,
                    user,
                    database,
                    client_addr,
                    state,
                    duration_ms: time_s.max(0) * 1000,
                    query,
                }
            })
            .collect())
    }

    /// Cancels the currently running query on a MySQL session (`KILL QUERY <id>`).
    pub async fn cancel_process(&self, id: i64) -> Result<bool, AppError> {
        if id <= 0 {
            return Err(AppError::Validation(format!("Invalid MySQL process ID: {id}")));
        }
        let sql = format!("KILL QUERY {id}");
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(true)
    }

    /// Terminates a MySQL connection (`KILL <id>`).
    pub async fn terminate_process(&self, id: i64) -> Result<bool, AppError> {
        if id <= 0 {
            return Err(AppError::Validation(format!("Invalid MySQL process ID: {id}")));
        }
        let sql = format!("KILL {id}");
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(true)
    }

    /// Fetches a single page of rows with server-side filtering, sorting, and pagination.
    pub async fn fetch_table_page(&self, req: &TablePageRequest) -> Result<QueryResult, AppError> {
        let start = Instant::now();
        let columns = self.list_columns(&req.schema, &req.table).await?;
        let built = build_table_page_sql_for(DbKind::Mysql, req)?;

        // Safe: build_table_page_sql_for(DbKind::Mysql, ...) backtick-quotes all identifiers,
        // allowlists operators, and emits every filter value, limit, and offset as `?` bind params.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(built.sql.as_str()));
        for val in &built.filter_params {
            query = bind_mysql_json(query, val);
        }
        query = query.bind(built.limit).bind(built.offset);

        let mysql_rows = query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let rows: Vec<Vec<serde_json::Value>> = mysql_rows.iter().map(decode_mysql_row).collect();
        let row_count = rows.len();

        Ok(QueryResult {
            columns,
            rows,
            row_count,
            execution_ms: start.elapsed().as_millis() as u64,
        })
    }
}

fn bind_mysql_json<'q>(
    query: sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments>,
    param: &'q serde_json::Value,
) -> sqlx::query::Query<'q, sqlx::MySql, sqlx::mysql::MySqlArguments> {
    match param {
        serde_json::Value::Null => query.bind(None::<String>),
        serde_json::Value::Bool(b) => query.bind(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                query.bind(i)
            } else if let Some(f) = n.as_f64() {
                query.bind(f)
            } else {
                query.bind(n.to_string())
            }
        }
        serde_json::Value::String(s) => query.bind(s.as_str()),
        other => query.bind(other.to_string()),
    }
}

fn is_numeric_mysql_type(data_type: &str) -> bool {
    let lower = data_type.to_ascii_lowercase();
    lower.starts_with("tinyint")
        || lower.starts_with("smallint")
        || lower.starts_with("mediumint")
        || lower.starts_with("int")
        || lower.starts_with("bigint")
        || lower.starts_with("decimal")
        || lower.starts_with("numeric")
        || lower.starts_with("float")
        || lower.starts_with("double")
        || lower.starts_with("newdecimal")
}

#[async_trait]
impl DbDriver for MysqlDriver {
    async fn connect(config: &ConnectionConfig, password: &str) -> Result<Self, AppError> {
        validate_config(config)?;
        let options = Self::build_options(config, password);
        let is_read_only = config.environment.is_read_only();

        let pool = MySqlPoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if is_read_only {
                        conn.execute("SET SESSION TRANSACTION READ ONLY").await?;
                    }
                    Ok(())
                })
            })
            .connect_with(options)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(Self {
            pool,
            environment: config.environment,
            write_unlocked: Arc::new(AtomicBool::new(false)),
        })
    }

    async fn list_tables(&self) -> Result<Vec<TableInfo>, AppError> {
        let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
            r#"
            SELECT
                t.TABLE_SCHEMA,
                t.TABLE_NAME,
                CAST(COALESCE(t.TABLE_ROWS, 0) AS SIGNED),
                EXISTS (
                    SELECT 1
                    FROM information_schema.TABLE_CONSTRAINTS tc
                    WHERE tc.TABLE_SCHEMA = t.TABLE_SCHEMA
                      AND tc.TABLE_NAME = t.TABLE_NAME
                      AND tc.CONSTRAINT_TYPE = 'PRIMARY KEY'
                )
            FROM information_schema.TABLES t
            WHERE t.TABLE_SCHEMA = DATABASE()
              AND t.TABLE_TYPE = 'BASE TABLE'
            ORDER BY t.TABLE_SCHEMA ASC, t.TABLE_NAME ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|(schema, name, estimated_rows, has_pk)| TableInfo {
                schema,
                name,
                estimated_rows: estimated_rows.max(0),
                has_primary_key: has_pk != 0,
            })
            .collect())
    }

    async fn query(&self, sql: &str) -> Result<QueryResult, AppError> {
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Query SQL tidak boleh kosong".into()));
        }

        let statements = crate::sql_script::split_statements(trimmed);
        if statements.is_empty() {
            return Err(AppError::Validation("Query SQL tidak boleh kosong".into()));
        }

        let start = Instant::now();
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let mut in_explicit_tx = false;
        let mut last_rows_result: Option<(Vec<ColumnInfo>, Vec<Vec<serde_json::Value>>)> = None;
        let mut summary_rows: Vec<Vec<serde_json::Value>> = Vec::new();
        let is_multi = statements.len() > 1;

        for (idx, stmt) in statements.iter().enumerate() {
            let kw = crate::sql_script::leading_keyword(&stmt.text);
            let is_tx_start = crate::sql_script::is_transaction_start(&stmt.text);
            let is_tx_end = crate::sql_script::is_transaction_end(&stmt.text);
            let expects_rows = matches!(
                kw.as_str(),
                "SELECT" | "WITH" | "SHOW" | "DESCRIBE" | "DESC" | "EXPLAIN" | "CALL" | "TABLE"
            );

            // Safe: runs user-authored SQL via MySQL's text/unprepared protocol (`raw_sql`)
            // so commands like START TRANSACTION / COMMIT / ROLLBACK / USE / LOCK TABLES
            // do not fail with MySQL error 1295 (COM_STMT_PREPARE unsupported).
            // Production pools enforce `SET SESSION TRANSACTION READ ONLY` at connect time.
            let exec_res = if expects_rows {
                match sqlx::raw_sql(sqlx::AssertSqlSafe(stmt.text.as_str()))
                    .fetch_all(&mut *conn)
                    .await
                {
                    Ok(mysql_rows) => {
                        let columns = mysql_rows
                            .first()
                            .map(|row| {
                                row.columns()
                                    .iter()
                                    .map(|col| {
                                        let data_type = col.type_info().name().to_string();
                                        let is_numeric = is_numeric_mysql_type(&data_type);
                                        ColumnInfo {
                                            name: col.name().to_string(),
                                            data_type,
                                            is_primary_key: false,
                                            is_numeric,
                                            ..Default::default()
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let rows: Vec<Vec<serde_json::Value>> =
                            mysql_rows.iter().map(decode_mysql_row).collect();
                        let count = rows.len();
                        last_rows_result = Some((columns, rows));
                        summary_rows.push(vec![
                            serde_json::Value::Number((idx as u64 + 1).into()),
                            serde_json::Value::String(crate::sql_script::statement_preview(&stmt.text, 56)),
                            serde_json::Value::String("OK".into()),
                            serde_json::Value::Number((count as u64).into()),
                        ]);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            } else {
                match sqlx::raw_sql(sqlx::AssertSqlSafe(stmt.text.as_str()))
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
                            serde_json::Value::Number((idx as u64 + 1).into()),
                            serde_json::Value::String(crate::sql_script::statement_preview(&stmt.text, 56)),
                            serde_json::Value::String("OK".into()),
                            serde_json::Value::Number(done.rows_affected().into()),
                        ]);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            };

            if let Err(e) = exec_res {
                if in_explicit_tx {
                    let _ = sqlx::raw_sql("ROLLBACK").execute(&mut *conn).await;
                }
                let prefix = if is_multi {
                    format!("Statement #{} ({}) gagal: ", idx + 1, crate::sql_script::leading_keyword(&stmt.text))
                } else {
                    String::new()
                };
                return Err(AppError::Database(format!("{prefix}{e}")));
            }
        }

        let execution_ms = start.elapsed().as_millis() as u64;
        if let Some((columns, rows)) = last_rows_result {
            let row_count = rows.len();
            Ok(QueryResult {
                columns,
                rows,
                row_count,
                execution_ms,
            })
        } else {
            let columns = vec![
                ColumnInfo {
                    name: "#".into(),
                    data_type: "int".into(),
                    is_primary_key: false,
                    is_numeric: true,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "affected_rows".into(),
                    data_type: "bigint".into(),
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

    fn set_write_unlocked(&self, unlocked: bool) {
        self.write_unlocked.store(unlocked, Ordering::Relaxed);
    }

    async fn apply_changes(&self, changes: &[RowChange]) -> Result<ApplyChangesResult, AppError> {
        if self.environment.is_read_only() && !self.is_write_unlocked() {
            return Err(AppError::ReadOnlyConnection);
        }
        if changes.is_empty() {
            return Ok(ApplyChangesResult {
                affected_rows: 0,
                statements: Vec::new(),
            });
        }

        let built_statements: Vec<_> = changes
            .iter()
            .map(|c| build_change_statement_for(DbKind::Mysql, c))
            .collect::<Result<Vec<_>, AppError>>()?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        if self.environment.is_read_only() && self.is_write_unlocked() {
            sqlx::query("SET TRANSACTION READ WRITE")
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(e.to_string()))?;
        }

        let mut total_affected: u64 = 0;
        let mut previews = Vec::with_capacity(built_statements.len());

        for stmt in built_statements {
            // Safe: build_change_statement_for(DbKind::Mysql, ...) backtick-quotes all identifiers
            // and binds every value via `?` placeholders.
            let mut query = sqlx::query(sqlx::AssertSqlSafe(stmt.sql.as_str()));
            for param in &stmt.params {
                query = bind_mysql_json(query, param);
            }

            let res = match query.execute(&mut *tx).await {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.rollback().await;
                    return Err(AppError::Database(e.to_string()));
                }
            };

            let affected = res.rows_affected();
            if stmt.expects_single_row && affected != 1 {
                let _ = tx.rollback().await;
                return Err(AppError::UnexpectedRowCount {
                    expected: 1,
                    actual: affected,
                });
            }

            total_affected += affected;
            previews.push(stmt.preview_sql);
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(ApplyChangesResult {
            affected_rows: total_affected,
            statements: previews,
        })
    }
}

/// Parses MySQL `enum('a','b','it''s')` or `set(...)` literal values into a vector.
pub fn parse_mysql_enum_values(column_type: &str) -> Vec<String> {
    let trimmed = column_type.trim();
    let lower = trimmed.to_ascii_lowercase();
    let inner = if let Some(rest) = lower.strip_prefix("enum(") {
        let start = trimmed.len() - rest.len();
        trimmed[start..].strip_suffix(')')
    } else if let Some(rest) = lower.strip_prefix("set(") {
        let start = trimmed.len() - rest.len();
        trimmed[start..].strip_suffix(')')
    } else {
        None
    };
    let Some(inner) = inner else {
        return Vec::new();
    };

    let mut values = Vec::new();
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\'' {
            let mut val = String::new();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(escaped) = chars.next() {
                        val.push(escaped);
                    }
                } else if c == '\'' {
                    if chars.peek() == Some(&'\'') {
                        chars.next();
                        val.push('\'');
                    } else {
                        break;
                    }
                } else {
                    val.push(c);
                }
            }
            values.push(val);
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config(env: Environment) -> ConnectionConfig {
        ConnectionConfig {
            id: "mysql-test".into(),
            name: "mysql_db".into(),
            kind: DbKind::Mysql,
            host: "localhost".into(),
            port: 3306,
            database: "toko".into(),
            username: "root".into(),
            environment: env,
            ssl_mode: SslMode::Prefer,
            ssl_ca_cert: String::new(),
        }
    }

    #[tokio::test]
    async fn production_mysql_pool_rejects_apply_changes() {
        let options = MysqlDriver::build_options(&sample_config(Environment::Production), "");
        let pool = MySqlPoolOptions::new()
            .max_connections(1)
            .connect_lazy_with(options);
        let driver = MysqlDriver {
            pool,
            environment: Environment::Production,
            write_unlocked: Arc::new(AtomicBool::new(false)),
        };
        let err = driver.apply_changes(&[]).await.unwrap_err();
        assert!(matches!(err, AppError::ReadOnlyConnection));
    }

    #[test]
    fn numeric_mysql_type_detection() {
        assert!(is_numeric_mysql_type("int unsigned"));
        assert!(is_numeric_mysql_type("decimal(10,2)"));
        assert!(is_numeric_mysql_type("bigint"));
        assert!(!is_numeric_mysql_type("varchar(255)"));
        assert!(!is_numeric_mysql_type("datetime"));
    }

    #[test]
    fn parses_mysql_enum_values_with_escaped_quotes() {
        assert_eq!(
            parse_mysql_enum_values("enum('pending','paid','it''s refunded','a\\'b')"),
            vec!["pending", "paid", "it's refunded", "a'b"]
        );
        assert!(parse_mysql_enum_values("varchar(255)").is_empty());
        assert_eq!(parse_mysql_enum_values("SET('read','write')"), vec!["read", "write"]);
    }
}
