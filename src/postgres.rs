use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{Column, ConnectOptions, Connection, Executor, PgPool, Row, TypeInfo};

use crate::decode::decode_pg_row;
use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, Environment, QueryResult,
    RowChange, SslMode, TableInfo, TablePageRequest,
};
use crate::error::AppError;
use crate::query_builder::build_table_page_sql;

#[derive(Debug, Clone)]
pub struct ConnectionTestResult {
    pub server_version: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone)]
pub struct PostgresDriver {
    pool: PgPool,
    environment: Environment,
    write_unlocked: Arc<AtomicBool>,
}

impl PostgresDriver {
    pub fn environment(&self) -> Environment {
        self.environment
    }

    pub fn is_write_unlocked(&self) -> bool {
        self.write_unlocked.load(Ordering::Relaxed)
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn build_options(config: &ConnectionConfig, password: &str) -> PgConnectOptions {
        let ssl_mode = match config.ssl_mode {
            SslMode::Disable => PgSslMode::Disable,
            SslMode::Prefer => PgSslMode::Prefer,
            SslMode::Require => PgSslMode::Require,
            SslMode::VerifyCa => PgSslMode::VerifyCa,
            SslMode::VerifyFull => PgSslMode::VerifyFull,
        };
        let mut opts = PgConnectOptions::new()
            .host(&config.host)
            .port(config.port)
            .database(&config.database)
            .username(&config.username)
            .password(password)
            .ssl_mode(ssl_mode)
            .disable_statement_logging();
        let ca = config.ssl_ca_cert.trim();
        if !ca.is_empty() {
            opts = opts.ssl_root_cert(ca);
        }
        opts
    }

    /// Tests connectivity by opening a short-lived connection and querying `server_version`.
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
            conn.execute("SET default_transaction_read_only = on")
                .await
                .map_err(|e| AppError::Database(e.to_string()))?;
        }

        let version: String = sqlx::query_scalar("SHOW server_version")
            .fetch_one(&mut conn)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let _ = conn.close().await;
        Ok(ConnectionTestResult {
            server_version: version,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    /// Fetches table column metadata including PostgreSQL type name and primary key membership.
    pub async fn list_columns(&self, schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        let rows: Vec<(String, String, bool)> = sqlx::query_as(
            r#"
            SELECT
                a.attname AS col_name,
                pg_catalog.format_type(a.atttypid, a.atttypmod) AS data_type,
                EXISTS (
                    SELECT 1
                    FROM pg_constraint con
                    WHERE con.conrelid = c.oid
                      AND con.contype = 'p'
                      AND a.attnum = ANY(con.conkey)
                ) AS is_primary_key
            FROM pg_attribute a
            JOIN pg_class c ON c.oid = a.attrelid
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = $1
              AND c.relname = $2
              AND a.attnum > 0
              AND NOT a.attisdropped
            ORDER BY a.attnum ASC
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|(name, data_type, is_primary_key)| {
                let is_numeric = is_numeric_pg_type(&data_type);
                ColumnInfo {
                    name,
                    data_type,
                    is_primary_key,
                    is_numeric,
                }
            })
            .collect())
    }

    /// Fetches a single page of rows with server-side filtering, sorting, and pagination.
    pub async fn fetch_table_page(&self, req: &TablePageRequest) -> Result<QueryResult, AppError> {
        let start = Instant::now();
        let columns = self.list_columns(&req.schema, &req.table).await?;
        let built = build_table_page_sql(req)?;

        // Safe: build_table_page_sql double-quotes all identifiers, allowlists operators,
        // and emits every filter value, limit, and offset as `$n` bind parameters.
        let mut query = sqlx::query(sqlx::AssertSqlSafe(built.sql.as_str()));
        for val in &built.filter_params {
            query = bind_pg_json(query, val);
        }
        query = query.bind(built.limit).bind(built.offset);

        let pg_rows = query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        let mut rows = Vec::with_capacity(pg_rows.len());
        for row in &pg_rows {
            rows.push(decode_pg_row(row));
        }
        let row_count = rows.len();

        Ok(QueryResult {
            columns,
            rows,
            row_count,
            execution_ms: start.elapsed().as_millis() as u64,
        })
    }
}

fn bind_pg_json<'q>(
    query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    param: &'q serde_json::Value,
) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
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

fn is_numeric_pg_type(data_type: &str) -> bool {
    let lower = data_type.to_ascii_lowercase();
    lower.starts_with("numeric")
        || lower.starts_with("decimal")
        || lower.starts_with("real")
        || lower.starts_with("double precision")
        || lower.starts_with("smallint")
        || lower.starts_with("integer")
        || lower.starts_with("bigint")
        || lower.starts_with("int")
}

pub fn validate_config(config: &ConnectionConfig) -> Result<(), AppError> {
    if config.host.trim().is_empty() {
        return Err(AppError::Validation("Host tidak boleh kosong".into()));
    }
    if config.port == 0 {
        return Err(AppError::Validation("Port tidak valid".into()));
    }
    if config.database.trim().is_empty() {
        return Err(AppError::Validation("Nama database tidak boleh kosong".into()));
    }
    if config.username.trim().is_empty() {
        return Err(AppError::Validation("User tidak boleh kosong".into()));
    }
    Ok(())
}

#[async_trait]
impl DbDriver for PostgresDriver {
    async fn connect(config: &ConnectionConfig, password: &str) -> Result<Self, AppError> {
        validate_config(config)?;
        let options = Self::build_options(config, password);
        let is_read_only = config.environment.is_read_only();

        let pool = PgPoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if is_read_only {
                        conn.execute("SET default_transaction_read_only = on").await?;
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
        let rows: Vec<(String, String, i64, bool)> = sqlx::query_as(
            r#"
            SELECT
                n.nspname AS schema_name,
                c.relname AS table_name,
                GREATEST(c.reltuples::bigint, 0) AS estimated_rows,
                EXISTS (
                    SELECT 1
                    FROM pg_constraint con
                    WHERE con.conrelid = c.oid
                      AND con.contype = 'p'
                ) AS has_primary_key
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE c.relkind IN ('r', 'p')
              AND n.nspname NOT IN ('pg_catalog', 'information_schema')
              AND n.nspname NOT LIKE 'pg_toast%'
            ORDER BY n.nspname ASC, c.relname ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(
                |(schema, name, estimated_rows, has_primary_key)| TableInfo {
                    schema,
                    name,
                    estimated_rows,
                    has_primary_key,
                },
            )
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
            let upper = stmt.text.to_ascii_uppercase();
            let expects_rows = matches!(
                kw.as_str(),
                "SELECT" | "WITH" | "SHOW" | "EXPLAIN" | "VALUES" | "TABLE"
            ) || upper.contains("RETURNING");

            // Safe: runs user-authored SQL via PostgreSQL simple query protocol (`raw_sql`)
            // on a single connection so multi-statement scripts and explicit transactions work.
            let exec_res = if expects_rows {
                match sqlx::raw_sql(sqlx::AssertSqlSafe(stmt.text.as_str()))
                    .fetch_all(&mut *conn)
                    .await
                {
                    Ok(pg_rows) => {
                        let columns = pg_rows
                            .first()
                            .map(|row| {
                                row.columns()
                                    .iter()
                                    .map(|col| {
                                        let data_type = col.type_info().name().to_string();
                                        let is_numeric = is_numeric_pg_type(&data_type);
                                        ColumnInfo {
                                            name: col.name().to_string(),
                                            data_type,
                                            is_primary_key: false,
                                            is_numeric,
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let rows: Vec<Vec<serde_json::Value>> =
                            pg_rows.iter().map(decode_pg_row).collect();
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
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "text".into(),
                    is_primary_key: false,
                    is_numeric: false,
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "text".into(),
                    is_primary_key: false,
                    is_numeric: false,
                },
                ColumnInfo {
                    name: "affected_rows".into(),
                    data_type: "bigint".into(),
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
            .map(crate::query_builder::build_change_statement)
            .collect::<Result<Vec<_>, AppError>>()?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        if self.environment.is_read_only() && self.is_write_unlocked() {
            sqlx::query("SET LOCAL TRANSACTION READ WRITE")
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(e.to_string()))?;
        }

        let mut total_affected: u64 = 0;
        let mut previews = Vec::with_capacity(built_statements.len());

        for stmt in built_statements {
            // Safe: build_change_statement quotes every identifier with `quote_ident`
            // and binds every value via `$n` placeholders.
            let mut query = sqlx::query(sqlx::AssertSqlSafe(stmt.sql.as_str()));
            for param in &stmt.params {
                query = bind_pg_json(query, param);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_config(env: Environment) -> ConnectionConfig {
        ConnectionConfig {
            id: "test".into(),
            name: "test_db".into(),
            kind: crate::driver::DbKind::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "postgres".into(),
            username: "postgres".into(),
            environment: env,
            ssl_mode: SslMode::Prefer,
            ssl_ca_cert: String::new(),
        }
    }

    #[test]
    fn validate_config_rejects_empty_fields() {
        let mut cfg = sample_config(Environment::Local);
        cfg.database.clear();
        assert!(matches!(validate_config(&cfg), Err(AppError::Validation(_))));

        let mut cfg2 = sample_config(Environment::Local);
        cfg2.port = 0;
        assert!(matches!(validate_config(&cfg2), Err(AppError::Validation(_))));
    }

    #[tokio::test]
    async fn production_pool_rejects_apply_changes() {
        let options = PostgresDriver::build_options(&sample_config(Environment::Production), "");
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_lazy_with(options);
        let driver = PostgresDriver {
            pool,
            environment: Environment::Production,
            write_unlocked: Arc::new(AtomicBool::new(false)),
        };
        let err = driver.apply_changes(&[]).await.unwrap_err();
        assert!(matches!(err, AppError::ReadOnlyConnection));
    }
}
