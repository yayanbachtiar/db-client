//! Pure SQL query builder for global cross-table value search (`Exact` or `Contains`).
//! Uses strict identifier quoting and single-quote escaping; never emits multi-statement SQL.

use crate::driver::{ColumnInfo, DbKind, quote_ident_for};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub schema: String,
    pub table: String,
    pub column: String,
    pub pk_column: String,
    pub pk_value: String,
    pub value: String,
}

/// Builds a safe, bounded `SELECT` query searching `needle` across `columns` of `(schema, table)`.
pub fn build_table_search_sql(
    kind: DbKind,
    schema: &str,
    table: &str,
    columns: &[ColumnInfo],
    needle: &str,
    exact: bool,
    limit: usize,
) -> Option<String> {
    let trimmed = needle.trim();
    if trimmed.is_empty() || table.trim().is_empty() || columns.is_empty() {
        return None;
    }
    let q = |ident: &str| quote_ident_for(kind, ident);
    let target = match kind {
        DbKind::Sqlite => q(table),
        _ => {
            if schema.trim().is_empty() {
                q(table)
            } else {
                format!("{}.{}", q(schema), q(table))
            }
        }
    };
    let esc = trimmed.replace('\'', "''");
    let capped_limit = limit.clamp(1, 50);

    let predicates: Vec<String> = columns
        .iter()
        .take(24)
        .map(|col| {
            let qc = q(&col.name);
            match kind {
                DbKind::Postgres => {
                    if exact {
                        format!("{qc}::text = '{esc}'")
                    } else {
                        format!("{qc}::text ILIKE '%{esc}%'")
                    }
                }
                DbKind::Mysql => {
                    if exact {
                        format!("CAST({qc} AS CHAR) = '{esc}'")
                    } else {
                        format!("CAST({qc} AS CHAR) LIKE '%{esc}%'")
                    }
                }
                DbKind::Sqlite => {
                    if exact {
                        format!("CAST({qc} AS TEXT) = '{esc}'")
                    } else {
                        format!("CAST({qc} AS TEXT) LIKE '%{esc}%'")
                    }
                }
            }
        })
        .collect();

    if predicates.is_empty() {
        return None;
    }

    Some(format!(
        "SELECT * FROM {target} WHERE {} LIMIT {capped_limit}",
        predicates.join(" OR ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(name: &str) -> ColumnInfo {
        ColumnInfo {
            name: name.into(),
            data_type: "text".into(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_exact_and_contains_search_sql_per_dialect() {
        let cols = vec![col("id"), col("email")];
        let pg = build_table_search_sql(DbKind::Postgres, "public", "users", &cols, "a'b", false, 5)
            .unwrap();
        assert_eq!(
            pg,
            "SELECT * FROM \"public\".\"users\" WHERE \"id\"::text ILIKE '%a''b%' OR \"email\"::text ILIKE '%a''b%' LIMIT 5"
        );

        let my = build_table_search_sql(DbKind::Mysql, "shop", "users", &cols, "42", true, 10)
            .unwrap();
        assert_eq!(
            my,
            "SELECT * FROM `shop`.`users` WHERE CAST(`id` AS CHAR) = '42' OR CAST(`email` AS CHAR) = '42' LIMIT 10"
        );

        let sq = build_table_search_sql(DbKind::Sqlite, "main", "users", &cols, "abc", false, 999)
            .unwrap();
        assert_eq!(
            sq,
            "SELECT * FROM \"users\" WHERE CAST(\"id\" AS TEXT) LIKE '%abc%' OR CAST(\"email\" AS TEXT) LIKE '%abc%' LIMIT 50"
        );
    }

    #[test]
    fn returns_none_for_empty_needle_or_columns() {
        assert!(build_table_search_sql(DbKind::Postgres, "public", "users", &[], "x", true, 5).is_none());
        assert!(
            build_table_search_sql(DbKind::Postgres, "public", "users", &[col("a")], "  ", true, 5)
                .is_none()
        );
    }
}
