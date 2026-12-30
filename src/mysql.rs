use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions, MySqlSslMode};
use sqlx::{Column, ConnectOptions, Connection, Executor, MySqlPool, Row, TypeInfo};

use crate::decode::decode_mysql_row;
use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, Environment, QueryResult,
    RowChange, SslMode, TableInfo, TablePageRequest,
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

    /// Fetches table column metadata including MySQL column type and primary key membership.
    pub async fn list_columns(&self, schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            r#"
            SELECT
                COLUMN_NAME,
                COLUMN_TYPE,
                COLUMN_KEY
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
            .map(|(name, data_type, col_key)| {
                let is_numeric = is_numeric_mysql_type(&data_type);
                ColumnInfo {
                    name,
                    data_type,
                    is_primary_key: col_key == "PRI",
                    is_numeric,
                }
            })
            .collect())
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
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "varchar".into(),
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
}
