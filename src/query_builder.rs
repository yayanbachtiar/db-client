use serde_json::Value;

use crate::driver::{DbKind, RowChange, TablePageRequest, quote_ident_for};
use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltQuery {
    pub sql: String,
    pub filter_params: Vec<String>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltStatement {
    pub sql: String,
    pub params: Vec<Value>,
    pub preview_sql: String,
    pub expects_single_row: bool,
}

fn placeholder(kind: DbKind, index: usize) -> String {
    match kind {
        DbKind::Postgres => format!("${index}"),
        DbKind::Mysql => "?".to_string(),
    }
}

/// Formats a JSON value purely for human-readable SQL preview (never executed directly).
pub fn format_preview_value(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_string(),
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        other => format!("'{}'", other.to_string().replace('\'', "''")),
    }
}

/// Builds a parameterized PostgreSQL UPDATE, DELETE, or INSERT statement.
pub fn build_change_statement(change: &RowChange) -> Result<BuiltStatement, AppError> {
    build_change_statement_for(DbKind::Postgres, change)
}

/// Builds a parameterized UPDATE, DELETE, or INSERT statement for the specified database engine.
/// Rejects UPDATE/DELETE on tables without a primary key (`AppError::MissingPrimaryKey`).
pub fn build_change_statement_for(
    kind: DbKind,
    change: &RowChange,
) -> Result<BuiltStatement, AppError> {
    match change {
        RowChange::Update {
            schema,
            table,
            primary_key,
            updates,
        } => {
            if primary_key.is_empty() {
                return Err(AppError::MissingPrimaryKey {
                    schema: schema.clone(),
                    table: table.clone(),
                });
            }
            if updates.is_empty() {
                return Err(AppError::Validation(
                    "Tidak ada kolom yang diubah untuk UPDATE".into(),
                ));
            }
            let target = format!(
                "{}.{}",
                quote_ident_for(kind, schema),
                quote_ident_for(kind, table)
            );
            let mut params = Vec::with_capacity(updates.len() + primary_key.len());
            let mut set_parts = Vec::with_capacity(updates.len());
            let mut preview_set = Vec::with_capacity(updates.len());

            for (col, val) in updates {
                let ph = placeholder(kind, params.len() + 1);
                let qcol = quote_ident_for(kind, col);
                set_parts.push(format!("{qcol} = {ph}"));
                preview_set.push(format!("{qcol} = {}", format_preview_value(val)));
                params.push(val.clone());
            }

            let mut where_parts = Vec::with_capacity(primary_key.len());
            let mut preview_where = Vec::with_capacity(primary_key.len());
            for (col, val) in primary_key {
                let ph = placeholder(kind, params.len() + 1);
                let qcol = quote_ident_for(kind, col);
                where_parts.push(format!("{qcol} = {ph}"));
                preview_where.push(format!("{qcol} = {}", format_preview_value(val)));
                params.push(val.clone());
            }

            Ok(BuiltStatement {
                sql: format!(
                    "UPDATE {target} SET {} WHERE {}",
                    set_parts.join(", "),
                    where_parts.join(" AND ")
                ),
                params,
                preview_sql: format!(
                    "UPDATE {target} SET {} WHERE {};",
                    preview_set.join(", "),
                    preview_where.join(" AND ")
                ),
                expects_single_row: true,
            })
        }
        RowChange::Delete {
            schema,
            table,
            primary_key,
        } => {
            if primary_key.is_empty() {
                return Err(AppError::MissingPrimaryKey {
                    schema: schema.clone(),
                    table: table.clone(),
                });
            }
            let target = format!(
                "{}.{}",
                quote_ident_for(kind, schema),
                quote_ident_for(kind, table)
            );
            let mut params = Vec::with_capacity(primary_key.len());
            let mut where_parts = Vec::with_capacity(primary_key.len());
            let mut preview_where = Vec::with_capacity(primary_key.len());

            for (col, val) in primary_key {
                let ph = placeholder(kind, params.len() + 1);
                let qcol = quote_ident_for(kind, col);
                where_parts.push(format!("{qcol} = {ph}"));
                preview_where.push(format!("{qcol} = {}", format_preview_value(val)));
                params.push(val.clone());
            }

            Ok(BuiltStatement {
                sql: format!("DELETE FROM {target} WHERE {}", where_parts.join(" AND ")),
                params,
                preview_sql: format!(
                    "DELETE FROM {target} WHERE {};",
                    preview_where.join(" AND ")
                ),
                expects_single_row: true,
            })
        }
        RowChange::Insert {
            schema,
            table,
            values,
        } => {
            if values.is_empty() {
                return Err(AppError::Validation(
                    "Tidak ada nilai kolom untuk INSERT".into(),
                ));
            }
            let target = format!(
                "{}.{}",
                quote_ident_for(kind, schema),
                quote_ident_for(kind, table)
            );
            let mut params = Vec::with_capacity(values.len());
            let mut cols = Vec::with_capacity(values.len());
            let mut placeholders = Vec::with_capacity(values.len());
            let mut preview_vals = Vec::with_capacity(values.len());

            for (col, val) in values {
                let ph = placeholder(kind, params.len() + 1);
                cols.push(quote_ident_for(kind, col));
                placeholders.push(ph);
                preview_vals.push(format_preview_value(val));
                params.push(val.clone());
            }

            Ok(BuiltStatement {
                sql: format!(
                    "INSERT INTO {target} ({}) VALUES ({})",
                    cols.join(", "),
                    placeholders.join(", ")
                ),
                params,
                preview_sql: format!(
                    "INSERT INTO {target} ({}) VALUES ({});",
                    cols.join(", "),
                    preview_vals.join(", ")
                ),
                expects_single_row: true,
            })
        }
    }
}

/// Validates and builds a parameterized PostgreSQL SELECT query for server-side paging.
pub fn build_table_page_sql(req: &TablePageRequest) -> Result<BuiltQuery, AppError> {
    build_table_page_sql_for(DbKind::Postgres, req)
}

/// Validates and builds a parameterized SELECT query for the specified database engine.
/// Values are always emitted as bind parameters (`$n` for PostgreSQL, `?` for MySQL).
pub fn build_table_page_sql_for(
    kind: DbKind,
    req: &TablePageRequest,
) -> Result<BuiltQuery, AppError> {
    if req.schema.trim().is_empty() || req.table.trim().is_empty() {
        return Err(AppError::Validation(
            "Schema dan nama tabel tidak boleh kosong".into(),
        ));
    }
    if req.limit <= 0 {
        return Err(AppError::Validation("Limit harus lebih dari 0".into()));
    }
    if req.offset < 0 {
        return Err(AppError::Validation("Offset tidak boleh negatif".into()));
    }

    let mut sql = format!(
        "SELECT * FROM {}.{}",
        quote_ident_for(kind, &req.schema),
        quote_ident_for(kind, &req.table)
    );
    let mut filter_params = Vec::with_capacity(req.filters.len());
    let mut clauses = Vec::with_capacity(req.filters.len());

    for filter in &req.filters {
        if filter.column.trim().is_empty() {
            return Err(AppError::Validation(
                "Nama kolom filter tidak boleh kosong".into(),
            ));
        }
        let col = quote_ident_for(kind, &filter.column);
        let op = filter.operator.trim().to_ascii_uppercase();
        match op.as_str() {
            "IS NULL" => clauses.push(format!("{col} IS NULL")),
            "IS NOT NULL" => clauses.push(format!("{col} IS NOT NULL")),
            "ILIKE" => {
                let ph = placeholder(kind, filter_params.len() + 1);
                match kind {
                    DbKind::Postgres => clauses.push(format!("{col}::text ILIKE {ph}")),
                    DbKind::Mysql => {
                        clauses.push(format!("LOWER(CAST({col} AS CHAR)) LIKE LOWER({ph})"))
                    }
                }
                filter_params.push(format!("%{}%", filter.value));
            }
            "=" | "!=" | ">" | "<" | ">=" | "<=" => {
                let ph = placeholder(kind, filter_params.len() + 1);
                match kind {
                    DbKind::Postgres => clauses.push(format!("{col}::text {op} {ph}")),
                    DbKind::Mysql => clauses.push(format!("CAST({col} AS CHAR) {op} {ph}")),
                }
                filter_params.push(filter.value.clone());
            }
            other => {
                return Err(AppError::Validation(format!(
                    "Operator filter tidak didukung: {other}"
                )));
            }
        }
    }

    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }

    if let Some(sort_col) = &req.sort_column
        && !sort_col.trim().is_empty()
    {
        sql.push_str(" ORDER BY ");
        sql.push_str(&quote_ident_for(kind, sort_col));
        sql.push(' ');
        sql.push_str(req.sort_direction.as_sql());
    }

    let limit_ph = placeholder(kind, filter_params.len() + 1);
    let offset_ph = placeholder(kind, filter_params.len() + 2);
    sql.push_str(&format!(" LIMIT {limit_ph} OFFSET {offset_ph}"));

    Ok(BuiltQuery {
        sql,
        filter_params,
        limit: req.limit,
        offset: req.offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::{SortDirection, TableFilter};

    #[test]
    fn builds_parameterized_query_with_quotes_and_order() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![
                TableFilter {
                    column: "status".into(),
                    operator: "=".into(),
                    value: "paid".into(),
                },
                TableFilter {
                    column: "customer".into(),
                    operator: "ILIKE".into(),
                    value: "sari".into(),
                },
            ],
            sort_column: Some("id".into()),
            sort_direction: SortDirection::Desc,
            limit: 50,
            offset: 100,
        };

        let built = build_table_page_sql(&req).expect("build query");
        assert_eq!(
            built.sql,
            "SELECT * FROM \"public\".\"orders\" WHERE \"status\"::text = $1 AND \"customer\"::text ILIKE $2 ORDER BY \"id\" DESC LIMIT $3 OFFSET $4"
        );
        assert_eq!(built.filter_params, vec!["paid", "%sari%"]);
        assert_eq!(built.limit, 50);
        assert_eq!(built.offset, 100);
    }

    #[test]
    fn builds_mysql_parameterized_query_with_backticks() {
        let req = TablePageRequest {
            schema: "toko".into(),
            table: "orders".into(),
            filters: vec![
                TableFilter {
                    column: "status".into(),
                    operator: "=".into(),
                    value: "paid".into(),
                },
                TableFilter {
                    column: "customer".into(),
                    operator: "ILIKE".into(),
                    value: "sari".into(),
                },
            ],
            sort_column: Some("id".into()),
            sort_direction: SortDirection::Desc,
            limit: 25,
            offset: 50,
        };

        let built = build_table_page_sql_for(DbKind::Mysql, &req).expect("build mysql query");
        assert_eq!(
            built.sql,
            "SELECT * FROM `toko`.`orders` WHERE CAST(`status` AS CHAR) = ? AND LOWER(CAST(`customer` AS CHAR)) LIKE LOWER(?) ORDER BY `id` DESC LIMIT ? OFFSET ?"
        );
        assert_eq!(built.filter_params, vec!["paid", "%sari%"]);
        assert_eq!(built.limit, 25);
        assert_eq!(built.offset, 50);
    }

    #[test]
    fn escapes_sql_injection_attempts_in_identifiers_and_values() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders\" ; DROP TABLE users; --".into(),
            filters: vec![TableFilter {
                column: "customer".into(),
                operator: "=".into(),
                value: "' OR '1'='1".into(),
            }],
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };

        let built = build_table_page_sql(&req).expect("build query");
        assert!(built.sql.contains("\"orders\"\" ; DROP TABLE users; --\""));
        assert!(!built.sql.contains("OR '1'='1"));
        assert_eq!(built.filter_params, vec!["' OR '1'='1"]);

        let mysql_req = TablePageRequest {
            schema: "toko".into(),
            table: "orders` ; DROP TABLE users; --".into(),
            filters: vec![TableFilter {
                column: "customer".into(),
                operator: "=".into(),
                value: "' OR '1'='1".into(),
            }],
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        let built_mysql = build_table_page_sql_for(DbKind::Mysql, &mysql_req).expect("mysql query");
        assert!(built_mysql.sql.contains("`orders`` ; DROP TABLE users; --`"));
        assert!(!built_mysql.sql.contains("OR '1'='1"));
    }

    #[test]
    fn rejects_invalid_operator() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![TableFilter {
                column: "id".into(),
                operator: "DROP".into(),
                value: "1".into(),
            }],
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };

        assert!(matches!(
            build_table_page_sql(&req),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn builds_parameterized_update_with_preview() {
        let change = RowChange::Update {
            schema: "public".into(),
            table: "orders".into(),
            primary_key: vec![("id".into(), Value::Number(1040.into()))],
            updates: vec![("total".into(), Value::Number(185000.into()))],
        };
        let built = build_change_statement(&change).expect("update");
        assert_eq!(
            built.sql,
            "UPDATE \"public\".\"orders\" SET \"total\" = $1 WHERE \"id\" = $2"
        );
        assert_eq!(
            built.preview_sql,
            "UPDATE \"public\".\"orders\" SET \"total\" = 185000 WHERE \"id\" = 1040;"
        );
        assert!(built.expects_single_row);

        let built_mysql = build_change_statement_for(DbKind::Mysql, &change).expect("mysql update");
        assert_eq!(
            built_mysql.sql,
            "UPDATE `public`.`orders` SET `total` = ? WHERE `id` = ?"
        );
        assert_eq!(
            built_mysql.preview_sql,
            "UPDATE `public`.`orders` SET `total` = 185000 WHERE `id` = 1040;"
        );
    }

    #[test]
    fn builds_parameterized_delete_and_insert() {
        let del = RowChange::Delete {
            schema: "public".into(),
            table: "orders".into(),
            primary_key: vec![("id".into(), Value::Number(1040.into()))],
        };
        let built_del = build_change_statement(&del).expect("delete");
        assert_eq!(
            built_del.sql,
            "DELETE FROM \"public\".\"orders\" WHERE \"id\" = $1"
        );

        let ins = RowChange::Insert {
            schema: "public".into(),
            table: "orders".into(),
            values: vec![
                ("customer".into(), Value::String("D'Ayu".into())),
                ("total".into(), Value::Number(99000.into())),
            ],
        };
        let built_ins = build_change_statement(&ins).expect("insert");
        assert_eq!(
            built_ins.sql,
            "INSERT INTO \"public\".\"orders\" (\"customer\", \"total\") VALUES ($1, $2)"
        );
        assert_eq!(
            built_ins.preview_sql,
            "INSERT INTO \"public\".\"orders\" (\"customer\", \"total\") VALUES ('D''Ayu', 99000);"
        );
    }

    #[test]
    fn rejects_update_and_delete_without_primary_key() {
        let upd = RowChange::Update {
            schema: "public".into(),
            table: "audit_log".into(),
            primary_key: vec![],
            updates: vec![("note".into(), Value::String("x".into()))],
        };
        assert!(matches!(
            build_change_statement(&upd),
            Err(AppError::MissingPrimaryKey { .. })
        ));

        let del = RowChange::Delete {
            schema: "public".into(),
            table: "audit_log".into(),
            primary_key: vec![],
        };
        assert!(matches!(
            build_change_statement(&del),
            Err(AppError::MissingPrimaryKey { .. })
        ));
    }
}
