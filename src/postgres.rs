use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{Column, ConnectOptions, Connection, Executor, PgPool, Row, TypeInfo};

use crate::decode::decode_pg_row;
use crate::driver::{
    ApplyChangesResult, CheckConstraintInfo, ColumnInfo, ConnectionConfig, DbDriver, Environment,
    ForeignKeyInfo, IndexInfo, ProcessInfo, QueryResult, RowChange, SslMode, TableInfo, TableKind,
    TablePageRequest, TableStructure,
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

    /// Fetches table column metadata including PostgreSQL type, nullability, default, PK order, comments, and enum values.
    pub async fn list_columns(&self, schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        let rows: Vec<(
            String,
            String,
            bool,
            Option<i32>,
            bool,
            Option<String>,
            Option<String>,
            Vec<String>,
        )> = sqlx::query_as(
            r#"
            SELECT
                a.attname AS col_name,
                pg_catalog.format_type(a.atttypid, a.atttypmod) AS data_type,
                (pk.conkey IS NOT NULL) AS is_primary_key,
                array_position(pk.conkey, a.attnum) AS pk_position,
                (NOT a.attnotnull) AS is_nullable,
                pg_catalog.pg_get_expr(ad.adbin, ad.adrelid) AS default_value,
                pg_catalog.col_description(c.oid, a.attnum) AS comment,
                ARRAY(
                    SELECT e.enumlabel::text
                    FROM pg_catalog.pg_enum e
                    WHERE e.enumtypid = a.atttypid
                    ORDER BY e.enumsortorder ASC
                ) AS enum_values
            FROM pg_catalog.pg_attribute a
            JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
            JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
            LEFT JOIN pg_catalog.pg_attrdef ad
              ON ad.adrelid = a.attrelid AND ad.adnum = a.attnum
            LEFT JOIN pg_catalog.pg_constraint pk
              ON pk.conrelid = c.oid AND pk.contype = 'p' AND a.attnum = ANY(pk.conkey)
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
            .map(
                |(
                    name,
                    data_type,
                    is_primary_key,
                    pk_position,
                    is_nullable,
                    default_value,
                    comment,
                    enum_values,
                )| {
                    let is_numeric = is_numeric_pg_type(&data_type);
                    ColumnInfo {
                        name,
                        data_type,
                        is_primary_key,
                        is_numeric,
                        is_nullable,
                        default_value,
                        pk_position: pk_position.and_then(|p| u16::try_from(p).ok()),
                        comment,
                        enum_values,
                    }
                },
            )
            .collect())
    }

    /// Introspects full table metadata: columns, indexes, foreign keys, and check constraints.
    pub async fn describe_table(&self, schema: &str, table: &str) -> Result<TableStructure, AppError> {
        let columns = self.list_columns(schema, table).await?;

        let relkind: Option<String> = sqlx::query_scalar(
            r#"
            SELECT c.relkind::text
            FROM pg_catalog.pg_class c
            JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = $1 AND c.relname = $2
            LIMIT 1
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();

        let kind = match relkind.as_deref() {
            Some("v") => TableKind::View,
            Some("m") => TableKind::MaterializedView,
            Some("p") => TableKind::PartitionedTable,
            _ => TableKind::Table,
        };

        let index_rows: Vec<(String, bool, bool, String, Vec<String>, String)> = sqlx::query_as(
            r#"
            SELECT
                i.relname AS index_name,
                ix.indisunique AS is_unique,
                ix.indisprimary AS is_primary,
                am.amname AS method,
                ARRAY(
                    SELECT a.attname::text
                    FROM unnest(ix.indkey) WITH ORDINALITY AS k(attnum, ord)
                    LEFT JOIN pg_catalog.pg_attribute a
                      ON a.attrelid = t.oid AND a.attnum = k.attnum
                    WHERE k.ord <= ix.indnkeyatts
                    ORDER BY k.ord
                ) AS columns,
                pg_catalog.pg_get_indexdef(ix.indexrelid) AS definition
            FROM pg_catalog.pg_index ix
            JOIN pg_catalog.pg_class t ON t.oid = ix.indrelid
            JOIN pg_catalog.pg_namespace n ON n.oid = t.relnamespace
            JOIN pg_catalog.pg_class i ON i.oid = ix.indexrelid
            JOIN pg_catalog.pg_am am ON am.oid = i.relam
            WHERE n.nspname = $1 AND t.relname = $2
            ORDER BY ix.indisprimary DESC, i.relname ASC
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let indexes = index_rows
            .into_iter()
            .map(|(name, is_unique, is_primary, method, columns, definition)| IndexInfo {
                name,
                columns,
                is_unique,
                is_primary,
                method,
                definition,
            })
            .collect();

        let fk_rows: Vec<(String, Vec<String>, String, String, Vec<String>, String, String)> =
            sqlx::query_as(
                r#"
                SELECT
                    con.conname AS name,
                    ARRAY(
                        SELECT a.attname::text
                        FROM unnest(con.conkey) WITH ORDINALITY AS k(attnum, ord)
                        JOIN pg_catalog.pg_attribute a
                          ON a.attrelid = con.conrelid AND a.attnum = k.attnum
                        ORDER BY k.ord
                    ) AS columns,
                    rn.nspname AS ref_schema,
                    rt.relname AS ref_table,
                    ARRAY(
                        SELECT ra.attname::text
                        FROM unnest(con.confkey) WITH ORDINALITY AS k(attnum, ord)
                        JOIN pg_catalog.pg_attribute ra
                          ON ra.attrelid = con.confrelid AND ra.attnum = k.attnum
                        ORDER BY k.ord
                    ) AS ref_columns,
                    con.confupdtype::text AS on_update,
                    con.confdeltype::text AS on_delete
                FROM pg_catalog.pg_constraint con
                JOIN pg_catalog.pg_class t ON t.oid = con.conrelid
                JOIN pg_catalog.pg_namespace n ON n.oid = t.relnamespace
                JOIN pg_catalog.pg_class rt ON rt.oid = con.confrelid
                JOIN pg_catalog.pg_namespace rn ON rn.oid = rt.relnamespace
                WHERE con.contype = 'f'
                  AND n.nspname = $1
                  AND t.relname = $2
                ORDER BY con.conname ASC
                "#,
            )
            .bind(schema)
            .bind(table)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();

        let foreign_keys = fk_rows
            .into_iter()
            .map(
                |(name, columns, ref_schema, ref_table, ref_columns, on_update, on_delete)| {
                    ForeignKeyInfo {
                        name,
                        columns,
                        ref_schema,
                        ref_table,
                        ref_columns,
                        on_update: pg_fk_action_label(&on_update).to_string(),
                        on_delete: pg_fk_action_label(&on_delete).to_string(),
                    }
                },
            )
            .collect();

        let check_rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT
                con.conname AS name,
                pg_catalog.pg_get_constraintdef(con.oid) AS expression
            FROM pg_catalog.pg_constraint con
            JOIN pg_catalog.pg_class t ON t.oid = con.conrelid
            JOIN pg_catalog.pg_namespace n ON n.oid = t.relnamespace
            WHERE con.contype = 'c'
              AND n.nspname = $1
              AND t.relname = $2
            ORDER BY con.conname ASC
            "#,
        )
        .bind(schema)
        .bind(table)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let checks = check_rows
            .into_iter()
            .map(|(name, expression)| CheckConstraintInfo { name, expression })
            .collect();

        Ok(TableStructure {
            schema: schema.to_string(),
            table: table.to_string(),
            kind,
            columns,
            indexes,
            foreign_keys,
            checks,
            raw_ddl: None,
        })
    }

    /// Lists active PostgreSQL backend sessions from `pg_stat_activity`.
    pub async fn list_processes(&self) -> Result<Vec<ProcessInfo>, AppError> {
        let rows: Vec<(i32, String, String, String, String, i64, String)> = sqlx::query_as(
            r#"
            SELECT
                pid,
                COALESCE(usename, '') AS usename,
                COALESCE(datname, '') AS datname,
                COALESCE(client_addr::text, '') AS client_addr,
                COALESCE(state, 'unknown') AS state,
                COALESCE(
                    (EXTRACT(EPOCH FROM (now() - COALESCE(query_start, backend_start))) * 1000)::bigint,
                    0
                ) AS duration_ms,
                COALESCE(query, '') AS query
            FROM pg_stat_activity
            WHERE pid <> pg_backend_pid()
            ORDER BY (state = 'active') DESC, duration_ms DESC
            LIMIT 200
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(
                |(pid, user, database, client_addr, state, duration_ms, query)| ProcessInfo {
                    id: pid as i64,
                    user,
                    database,
                    client_addr,
                    state,
                    duration_ms: duration_ms.max(0),
                    query,
                },
            )
            .collect())
    }

    /// Cancels the currently running query on a PostgreSQL backend PID (`pg_cancel_backend`).
    pub async fn cancel_process(&self, pid: i64) -> Result<bool, AppError> {
        let pid32 = i32::try_from(pid)
            .map_err(|_| AppError::Validation(format!("Invalid PostgreSQL PID: {pid}")))?;
        let cancelled: bool = sqlx::query_scalar("SELECT pg_cancel_backend($1)")
            .bind(pid32)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(cancelled)
    }

    /// Terminates a PostgreSQL backend session (`pg_terminate_backend`).
    pub async fn terminate_process(&self, pid: i64) -> Result<bool, AppError> {
        let pid32 = i32::try_from(pid)
            .map_err(|_| AppError::Validation(format!("Invalid PostgreSQL PID: {pid}")))?;
        let terminated: bool = sqlx::query_scalar("SELECT pg_terminate_backend($1)")
            .bind(pid32)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(terminated)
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
                                            ..Default::default()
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
                    ..Default::default()
                },
                ColumnInfo {
                    name: "statement".into(),
                    data_type: "text".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "text".into(),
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

fn pg_fk_action_label(code: &str) -> &'static str {
    match code {
        "a" => "NO ACTION",
        "r" => "RESTRICT",
        "c" => "CASCADE",
        "n" => "SET NULL",
        "d" => "SET DEFAULT",
        _ => "NO ACTION",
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
