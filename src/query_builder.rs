use serde_json::Value;

use crate::driver::{DbKind, RowChange, TablePageRequest, quote_ident_for};
use crate::error::AppError;

/// Maximum number of bound items accepted in a single `IN (...)` filter chip.
pub const MAX_IN_FILTER_VALUES: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltQuery {
    pub sql: String,
    pub filter_params: Vec<Value>,
    pub limit: i64,
    pub offset: i64,
}

fn is_boolean_type(data_type: Option<&str>) -> bool {
    let Some(dt) = data_type else {
        return false;
    };
    let lower = dt.trim().to_ascii_lowercase();
    matches!(lower.as_str(), "bool" | "boolean")
}

/// Returns a safe PostgreSQL cast suffix (`::uuid`, `::date`, `::timestamptz`, etc.)
/// so comparisons against typed columns stay index-friendly.
fn pg_typed_cast(data_type: Option<&str>) -> Option<&'static str> {
    let dt = data_type?.trim().to_ascii_lowercase();
    if dt == "uuid" {
        Some("::uuid")
    } else if dt == "date" {
        Some("::date")
    } else if dt.starts_with("timestamp with time zone") || dt == "timestamptz" {
        Some("::timestamptz")
    } else if dt.starts_with("timestamp") {
        Some("::timestamp")
    } else if dt.starts_with("numeric") || dt.starts_with("decimal") {
        Some("::numeric")
    } else {
        None
    }
}

/// Coerces a raw filter input string into a typed JSON bind value based on column metadata.
pub fn coerce_filter_value(
    raw: &str,
    data_type: Option<&str>,
    is_numeric: bool,
) -> Result<Value, AppError> {
    let trimmed = raw.trim();
    if is_boolean_type(data_type) {
        return match trimmed.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" => Ok(Value::Bool(true)),
            "false" | "f" | "0" => Ok(Value::Bool(false)),
            _ => Err(AppError::Validation(format!(
                "Nilai boolean tidak valid: '{trimmed}' (gunakan true/false)"
            ))),
        };
    }
    if is_numeric {
        let dt_low = data_type.unwrap_or("").trim().to_ascii_lowercase();
        if dt_low.starts_with("numeric") || dt_low.starts_with("decimal") {
            trimmed.parse::<f64>().map_err(|_| {
                AppError::Validation(format!("Nilai numerik tidak valid: '{trimmed}'"))
            })?;
            return Ok(Value::String(trimmed.to_string()));
        }
        if let Ok(i) = trimmed.parse::<i64>() {
            return Ok(Value::Number(i.into()));
        }
        if let Ok(f) = trimmed.parse::<f64>()
            && let Some(num) = serde_json::Number::from_f64(f)
        {
            return Ok(Value::Number(num));
        }
        return Err(AppError::Validation(format!(
            "Nilai numerik tidak valid: '{trimmed}'"
        )));
    }
    Ok(Value::String(raw.to_string()))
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
        DbKind::Mysql | DbKind::Sqlite => "?".to_string(),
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
        let dt = filter.data_type.as_deref();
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
                    DbKind::Sqlite => {
                        clauses.push(format!("LOWER(CAST({col} AS TEXT)) LIKE LOWER({ph})"))
                    }
                }
                filter_params.push(Value::String(format!("%{}%", filter.value)));
            }
            "IN" => {
                let items: Vec<&str> = filter
                    .value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                if items.is_empty() {
                    return Err(AppError::Validation(
                        "Nilai filter IN tidak boleh kosong (pisahkan dengan koma)".into(),
                    ));
                }
                if items.len() > MAX_IN_FILTER_VALUES {
                    return Err(AppError::Validation(format!(
                        "Filter IN maksimal {MAX_IN_FILTER_VALUES} nilai"
                    )));
                }
                let mut phs = Vec::with_capacity(items.len());
                let cast = if kind == DbKind::Postgres {
                    pg_typed_cast(dt).unwrap_or("")
                } else {
                    ""
                };
                for item in items {
                    let coerced = coerce_filter_value(item, dt, filter.is_numeric)?;
                    let ph = placeholder(kind, filter_params.len() + 1);
                    phs.push(format!("{ph}{cast}"));
                    filter_params.push(coerced);
                }
                clauses.push(format!("{col} IN ({})", phs.join(", ")));
            }
            "=" | "!=" | ">" | "<" | ">=" | "<=" => {
                let coerced = coerce_filter_value(&filter.value, dt, filter.is_numeric)?;
                let ph = placeholder(kind, filter_params.len() + 1);
                let cast = if kind == DbKind::Postgres {
                    pg_typed_cast(dt).unwrap_or("")
                } else {
                    ""
                };
                // Keep column uncast so B-tree indexes remain usable across PG/MySQL/SQLite.
                clauses.push(format!("{col} {op} {ph}{cast}"));
                filter_params.push(coerced);
            }
            other => {
                return Err(AppError::Validation(format!(
                    "Operator filter tidak didukung: {other}"
                )));
            }
        }
    }

    if let Some(raw_where) = req.raw_where.as_deref() {
        let trimmed = raw_where.trim();
        if !trimmed.is_empty() {
            let stmts = crate::sql_script::split_statements(trimmed);
            if stmts.len() != 1 {
                return Err(AppError::Validation(
                    "Raw WHERE harus berisi tepat satu ekspresi tanpa ';'".into(),
                ));
            }
            let trailing = &trimmed[stmts[0].end_byte..];
            if trailing.contains(';') {
                return Err(AppError::Validation(
                    "Raw WHERE tidak boleh diakhiri atau mengandung ';'".into(),
                ));
            }
            clauses.push(format!("({})", stmts[0].text));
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

    fn tf(column: &str, operator: &str, value: &str) -> TableFilter {
        TableFilter {
            column: column.into(),
            operator: operator.into(),
            value: value.into(),
            is_numeric: false,
            data_type: None,
        }
    }

    fn tf_typed(
        column: &str,
        operator: &str,
        value: &str,
        is_numeric: bool,
        data_type: &str,
    ) -> TableFilter {
        TableFilter {
            column: column.into(),
            operator: operator.into(),
            value: value.into(),
            is_numeric,
            data_type: Some(data_type.into()),
        }
    }

    #[test]
    fn builds_parameterized_query_with_quotes_and_order() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![
                tf("status", "=", "paid"),
                tf("customer", "ILIKE", "sari"),
            ],
            raw_where: None,
            sort_column: Some("id".into()),
            sort_direction: SortDirection::Desc,
            limit: 50,
            offset: 100,
        };

        let built = build_table_page_sql(&req).expect("build query");
        assert_eq!(
            built.sql,
            "SELECT * FROM \"public\".\"orders\" WHERE \"status\" = $1 AND \"customer\"::text ILIKE $2 ORDER BY \"id\" DESC LIMIT $3 OFFSET $4"
        );
        assert_eq!(
            built.filter_params,
            vec![Value::String("paid".into()), Value::String("%sari%".into())]
        );
        assert_eq!(built.limit, 50);
        assert_eq!(built.offset, 100);
    }

    #[test]
    fn builds_mysql_parameterized_query_with_backticks() {
        let req = TablePageRequest {
            schema: "toko".into(),
            table: "orders".into(),
            filters: vec![
                tf("status", "=", "paid"),
                tf("customer", "ILIKE", "sari"),
            ],
            raw_where: None,
            sort_column: Some("id".into()),
            sort_direction: SortDirection::Desc,
            limit: 25,
            offset: 50,
        };

        let built = build_table_page_sql_for(DbKind::Mysql, &req).expect("build mysql query");
        assert_eq!(
            built.sql,
            "SELECT * FROM `toko`.`orders` WHERE `status` = ? AND LOWER(CAST(`customer` AS CHAR)) LIKE LOWER(?) ORDER BY `id` DESC LIMIT ? OFFSET ?"
        );
        assert_eq!(
            built.filter_params,
            vec![Value::String("paid".into()), Value::String("%sari%".into())]
        );
        assert_eq!(built.limit, 25);
        assert_eq!(built.offset, 50);
    }

    #[test]
    fn builds_typed_numeric_bool_null_and_in_filters() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![
                tf_typed("id", ">", "20", true, "bigint"),
                tf_typed("paid", "=", "true", false, "boolean"),
                tf("deleted_at", "IS NULL", ""),
                tf_typed("tenant_id", "IN", "10, 20, 30", true, "integer"),
            ],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 25,
            offset: 0,
        };

        let built = build_table_page_sql_for(DbKind::Postgres, &req).expect("pg typed");
        assert_eq!(
            built.sql,
            "SELECT * FROM \"public\".\"orders\" WHERE \"id\" > $1 AND \"paid\" = $2 AND \"deleted_at\" IS NULL AND \"tenant_id\" IN ($3, $4, $5) LIMIT $6 OFFSET $7"
        );
        assert_eq!(
            built.filter_params,
            vec![
                Value::Number(20.into()),
                Value::Bool(true),
                Value::Number(10.into()),
                Value::Number(20.into()),
                Value::Number(30.into()),
            ]
        );

        let sqlite = build_table_page_sql_for(DbKind::Sqlite, &req).expect("sqlite typed");
        assert_eq!(
            sqlite.sql,
            "SELECT * FROM \"public\".\"orders\" WHERE \"id\" > ? AND \"paid\" = ? AND \"deleted_at\" IS NULL AND \"tenant_id\" IN (?, ?, ?) LIMIT ? OFFSET ?"
        );
    }

    #[test]
    fn rejects_invalid_typed_and_in_filter_values() {
        let bad_num = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![tf_typed("id", "=", "abc", true, "integer")],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        assert!(matches!(
            build_table_page_sql(&bad_num),
            Err(AppError::Validation(_))
        ));

        let bad_bool = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![tf_typed("active", "=", "maybe", false, "boolean")],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        assert!(matches!(
            build_table_page_sql(&bad_bool),
            Err(AppError::Validation(_))
        ));

        let empty_in = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![tf("status", "IN", " , , ")],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        assert!(matches!(
            build_table_page_sql(&empty_in),
            Err(AppError::Validation(_))
        ));

        let too_many = (0..=MAX_IN_FILTER_VALUES)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let big_in = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![tf_typed("id", "IN", &too_many, true, "integer")],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        assert!(matches!(
            build_table_page_sql(&big_in),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn validates_raw_where_rejects_semicolons() {
        let ok = TablePageRequest {
            schema: "public".into(),
            table: "orders".into(),
            filters: vec![],
            raw_where: Some("total > 100 AND status != 'cancelled'".into()),
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };
        let built = build_table_page_sql(&ok).expect("raw where ok");
        assert!(built.sql.contains("WHERE (total > 100 AND status != 'cancelled')"));

        let multi = TablePageRequest {
            raw_where: Some("1=1; DROP TABLE users".into()),
            ..ok.clone()
        };
        assert!(matches!(
            build_table_page_sql(&multi),
            Err(AppError::Validation(_))
        ));

        let trailing_semi = TablePageRequest {
            raw_where: Some("total > 10;".into()),
            ..ok
        };
        assert!(matches!(
            build_table_page_sql(&trailing_semi),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn escapes_sql_injection_attempts_in_identifiers_and_values() {
        let req = TablePageRequest {
            schema: "public".into(),
            table: "orders\" ; DROP TABLE users; --".into(),
            filters: vec![tf("customer", "=", "' OR '1'='1")],
            raw_where: None,
            sort_column: None,
            sort_direction: SortDirection::Asc,
            limit: 10,
            offset: 0,
        };

        let built = build_table_page_sql(&req).expect("build query");
        assert!(built.sql.contains("\"orders\"\" ; DROP TABLE users; --\""));
        assert!(!built.sql.contains("OR '1'='1"));
        assert_eq!(built.filter_params, vec![Value::String("' OR '1'='1".into())]);

        let mysql_req = TablePageRequest {
            schema: "toko".into(),
            table: "orders` ; DROP TABLE users; --".into(),
            filters: vec![tf("customer", "=", "' OR '1'='1")],
            raw_where: None,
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
            filters: vec![tf("id", "DROP", "1")],
            raw_where: None,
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
