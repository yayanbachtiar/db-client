//! Context-aware SQL autocomplete engine (pure logic, independent of egui).

use std::collections::{HashMap, HashSet};

use crate::driver::{ColumnInfo, TableInfo};

pub const SQL_AUTOCOMPLETE_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "LIMIT",
    "OFFSET",
    "ORDER BY",
    "GROUP BY",
    "HAVING",
    "JOIN",
    "LEFT JOIN",
    "INNER JOIN",
    "RIGHT JOIN",
    "ON",
    "AS",
    "AND",
    "OR",
    "NOT",
    "IN",
    "IS NULL",
    "IS NOT NULL",
    "LIKE",
    "BETWEEN",
    "DISTINCT",
    "COUNT(*)",
    "SUM",
    "AVG",
    "MIN",
    "MAX",
    "DESC",
    "ASC",
    "EXPLAIN",
    "EXPLAIN ANALYZE",
    "INSERT INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE FROM",
    "CREATE TABLE",
    "CREATE INDEX",
    "ALTER TABLE",
    "DROP TABLE",
    "TRUNCATE TABLE",
    "SHOW TABLES",
    "DESCRIBE",
    "START TRANSACTION",
    "BEGIN",
    "COMMIT",
    "ROLLBACK",
    "SAVEPOINT",
    "RELEASE SAVEPOINT",
    "EXISTS",
    "NOT EXISTS",
    "UNION",
    "UNION ALL",
    "CASE WHEN",
    "COALESCE",
    "NOW()",
    "COUNT",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Table,
    Column,
}

impl CompletionKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Keyword => "KW",
            Self::Table => "TBL",
            Self::Column => "COL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub kind: CompletionKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRef {
    pub schema: Option<String>,
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlContext {
    Keyword,
    Table,
    Column { qualifier: Option<String> },
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '.'
}

fn is_alias_terminator(word_upper: &str) -> bool {
    matches!(
        word_upper,
        "WHERE"
            | "ON"
            | "JOIN"
            | "LEFT"
            | "RIGHT"
            | "INNER"
            | "OUTER"
            | "CROSS"
            | "GROUP"
            | "ORDER"
            | "LIMIT"
            | "OFFSET"
            | "HAVING"
            | "UNION"
            | "SET"
            | "VALUES"
            | "SELECT"
            | "FROM"
            | "INTO"
    )
}

/// Converts a char index into a byte index within `s`, clamped to `s.len()`.
pub fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Extracts the identifier token immediately before `cursor_char` (including `alias.col`).
/// Returns `(start_char_idx, prefix)`.
pub fn extract_word_prefix(sql: &str, cursor_char: usize) -> (usize, String) {
    let chars: Vec<char> = sql.chars().collect();
    let end = cursor_char.min(chars.len());
    let mut start = end;
    while start > 0 && is_ident_char(chars[start - 1]) {
        start -= 1;
    }
    (start, chars[start..end].iter().collect())
}

/// Parses referenced tables and optional aliases from `FROM`, `JOIN`, `UPDATE`, and `INTO`.
pub fn extract_referenced_tables(sql: &str) -> Vec<TableRef> {
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .collect();

    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let upper = tokens[i].to_ascii_uppercase();
        if matches!(upper.as_str(), "FROM" | "JOIN" | "UPDATE" | "INTO")
            && let Some(raw_tbl) = tokens.get(i + 1)
        {
            let cleaned = raw_tbl.trim_matches(|c| c == '`' || c == '"');
            if !cleaned.is_empty() && !is_alias_terminator(&cleaned.to_ascii_uppercase()) {
                let (schema, name) = if let Some((s, n)) = cleaned.split_once('.') {
                    (Some(s.to_string()), n.to_string())
                } else {
                    (None, cleaned.to_string())
                };
                let mut alias = None;
                let mut consumed = 2;
                if let Some(next) = tokens.get(i + 2) {
                    let next_up = next.to_ascii_uppercase();
                    if next_up == "AS" {
                        if let Some(a) = tokens.get(i + 3) {
                            let a_clean = a.trim_matches(|c| c == '`' || c == '"');
                            if !a_clean.is_empty() {
                                alias = Some(a_clean.to_string());
                                consumed = 4;
                            }
                        }
                    } else if !is_alias_terminator(&next_up)
                        && next
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        alias = Some(next.to_string());
                        consumed = 3;
                    }
                }
                out.push(TableRef {
                    schema,
                    name,
                    alias,
                });
                i += consumed;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Determines whether the cursor expects a keyword, table name, or column name.
pub fn detect_context(sql: &str, cursor_char: usize) -> SqlContext {
    let (start, prefix) = extract_word_prefix(sql, cursor_char);
    if let Some((qualifier, _)) = prefix.split_once('.')
        && !qualifier.is_empty()
    {
        return SqlContext::Column {
            qualifier: Some(qualifier.to_string()),
        };
    }

    let before_byte = char_to_byte_idx(sql, start);
    let before = &sql[..before_byte];
    let prev_words: Vec<String> = before
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_uppercase())
        .collect();

    if let Some(last) = prev_words.last() {
        if matches!(last.as_str(), "FROM" | "JOIN" | "UPDATE" | "INTO" | "DESCRIBE") {
            return SqlContext::Table;
        }
        if matches!(
            last.as_str(),
            "SELECT" | "WHERE" | "AND" | "OR" | "ON" | "SET" | "HAVING" | "BY"
        ) {
            return SqlContext::Column { qualifier: None };
        }
    }

    // If inside a SELECT/WHERE clause after a comma, prefer columns as well.
    if let Some(last_kw) = prev_words.iter().rev().find(|w| {
        matches!(
            w.as_str(),
            "SELECT" | "FROM" | "WHERE" | "ORDER" | "GROUP" | "LIMIT" | "OFFSET"
        )
    }) && matches!(last_kw.as_str(), "SELECT" | "WHERE" | "ORDER" | "GROUP")
    {
        return SqlContext::Column { qualifier: None };
    }

    SqlContext::Keyword
}

fn lookup_columns<'a>(
    column_cache: &'a HashMap<String, Vec<ColumnInfo>>,
    table_name: &str,
) -> Option<&'a [ColumnInfo]> {
    if let Some(cols) = column_cache.get(table_name) {
        return Some(cols.as_slice());
    }
    let target_low = table_name.to_ascii_lowercase();
    let target_bare = target_low
        .split_once('.')
        .map(|(_, tbl)| tbl)
        .unwrap_or(&target_low);
    column_cache
        .iter()
        .find(|(k, _)| {
            let k_low = k.to_ascii_lowercase();
            let k_bare = k_low
                .split_once('.')
                .map(|(_, tbl)| tbl)
                .unwrap_or(&k_low);
            k_low == target_low || k_bare == target_bare
        })
        .map(|(_, v)| v.as_slice())
}

/// Computes ranked autocomplete suggestions for the current cursor position.
pub fn suggest(
    sql: &str,
    cursor_char: usize,
    tables: &[TableInfo],
    column_cache: &HashMap<String, Vec<ColumnInfo>>,
    max_items: usize,
) -> Vec<CompletionItem> {
    let (_, raw_prefix) = extract_word_prefix(sql, cursor_char);
    let ctx = detect_context(sql, cursor_char);
    let refs = extract_referenced_tables(sql);

    let (match_prefix, is_qualified) = if let Some((_, after_dot)) = raw_prefix.split_once('.') {
        (after_dot.to_ascii_lowercase(), true)
    } else {
        (raw_prefix.to_ascii_lowercase(), false)
    };

    let mut items = Vec::new();
    let mut seen = HashSet::new();

    let push_unique = |items: &mut Vec<CompletionItem>,
                       seen: &mut HashSet<(String, u8)>,
                       item: CompletionItem| {
        let key = (item.label.to_ascii_lowercase(), item.kind as u8);
        if seen.insert(key) {
            items.push(item);
        }
    };

    let add_columns_for_table =
        |items: &mut Vec<CompletionItem>,
         seen: &mut HashSet<(String, u8)>,
         table_name: &str,
         allow_contains: bool| {
            if let Some(cols) = lookup_columns(column_cache, table_name) {
                for pass in [true, false] {
                    if !pass && (!allow_contains || match_prefix.is_empty()) {
                        continue;
                    }
                    for col in cols {
                        let name_low = col.name.to_ascii_lowercase();
                        let matched = if match_prefix.is_empty() {
                            pass
                        } else if pass {
                            name_low.starts_with(&match_prefix)
                        } else {
                            !name_low.starts_with(&match_prefix)
                                && name_low.contains(&match_prefix)
                        };
                        if matched {
                            push_unique(
                                items,
                                seen,
                                CompletionItem {
                                    label: col.name.clone(),
                                    insert_text: col.name.clone(),
                                    kind: CompletionKind::Column,
                                    detail: format!("{table_name} · {}", col.data_type),
                                },
                            );
                        }
                    }
                }
            }
        };

    match ctx {
        SqlContext::Column {
            qualifier: Some(ref q),
        } => {
            let q_low = q.to_ascii_lowercase();
            let matched = refs.iter().find(|r| {
                r.alias
                    .as_deref()
                    .is_some_and(|a| a.to_ascii_lowercase() == q_low)
                    || r.name.to_ascii_lowercase() == q_low
            });
            if let Some(tbl) = matched {
                add_columns_for_table(&mut items, &mut seen, &tbl.name, true);
            } else {
                add_columns_for_table(&mut items, &mut seen, q, true);
            }
        }
        SqlContext::Table => {
            for pass in [true, false] {
                if !pass && match_prefix.is_empty() {
                    continue;
                }
                for tbl in tables {
                    let name_low = tbl.name.to_ascii_lowercase();
                    let matched = if match_prefix.is_empty() {
                        pass
                    } else if pass {
                        name_low.starts_with(&match_prefix)
                    } else {
                        !name_low.starts_with(&match_prefix) && name_low.contains(&match_prefix)
                    };
                    if matched {
                        push_unique(
                            &mut items,
                            &mut seen,
                            CompletionItem {
                                label: tbl.name.clone(),
                                insert_text: tbl.name.clone(),
                                kind: CompletionKind::Table,
                                detail: tbl.schema.clone(),
                            },
                        );
                    }
                }
            }
        }
        SqlContext::Column { qualifier: None } => {
            // Prioritize prefix column matches from referenced tables, then substring matches.
            for r in &refs {
                add_columns_for_table(&mut items, &mut seen, &r.name, false);
            }
            if !match_prefix.is_empty() {
                for r in &refs {
                    add_columns_for_table(&mut items, &mut seen, &r.name, true);
                }
            }
            if !is_qualified && !match_prefix.is_empty() {
                for kw in SQL_AUTOCOMPLETE_KEYWORDS {
                    if kw.to_ascii_lowercase().starts_with(&match_prefix) {
                        push_unique(
                            &mut items,
                            &mut seen,
                            CompletionItem {
                                label: (*kw).to_string(),
                                insert_text: (*kw).to_string(),
                                kind: CompletionKind::Keyword,
                                detail: "SQL".to_string(),
                            },
                        );
                    }
                }
            }
        }
        SqlContext::Keyword => {
            if !match_prefix.is_empty() {
                for kw in SQL_AUTOCOMPLETE_KEYWORDS {
                    if kw.to_ascii_lowercase().starts_with(&match_prefix) {
                        push_unique(
                            &mut items,
                            &mut seen,
                            CompletionItem {
                                label: (*kw).to_string(),
                                insert_text: (*kw).to_string(),
                                kind: CompletionKind::Keyword,
                                detail: "SQL".to_string(),
                            },
                        );
                    }
                }
                for tbl in tables {
                    if tbl.name.to_ascii_lowercase().starts_with(&match_prefix) {
                        push_unique(
                            &mut items,
                            &mut seen,
                            CompletionItem {
                                label: tbl.name.clone(),
                                insert_text: tbl.name.clone(),
                                kind: CompletionKind::Table,
                                detail: tbl.schema.clone(),
                            },
                        );
                    }
                }
            } else {
                for kw in ["SELECT", "EXPLAIN", "EXPLAIN ANALYZE", "LIMIT", "WHERE", "FROM"] {
                    push_unique(
                        &mut items,
                        &mut seen,
                        CompletionItem {
                            label: kw.to_string(),
                            insert_text: kw.to_string(),
                            kind: CompletionKind::Keyword,
                            detail: "SQL".to_string(),
                        },
                    );
                }
            }
        }
    }

    items.truncate(max_items);
    items
}

/// Returns whether the autocomplete popup should automatically open/stay open
/// for the given typed prefix and computed suggestions.
///
/// Suppresses noisy popups when the user has already finished typing a valid
/// keyword, table name, or column name (exact case-insensitive match).
pub fn should_auto_suggest(raw_prefix: &str, items: &[CompletionItem]) -> bool {
    if items.is_empty() {
        return false;
    }
    if raw_prefix.ends_with('.') {
        return true;
    }
    let match_prefix = if let Some((_, after_dot)) = raw_prefix.split_once('.') {
        after_dot
    } else {
        raw_prefix
    };
    if match_prefix.chars().count() < 2 {
        return false;
    }
    // If the user has already typed an exact match to any suggested item,
    // don't keep nagging them with the popup (they can still press Ctrl+Space / Alt+Space).
    if items
        .iter()
        .any(|it| it.insert_text.eq_ignore_ascii_case(match_prefix))
    {
        return false;
    }
    true
}

/// Applies the selected completion at `cursor_char`, preserving any `alias.` qualifier.
/// Returns `(updated_sql, new_cursor_char)`.
pub fn apply_completion(sql: &str, cursor_char: usize, insert_text: &str) -> (String, usize) {
    let (start_char, raw_prefix) = extract_word_prefix(sql, cursor_char);
    let replace_start_char = if let Some((qual, _)) = raw_prefix.split_once('.') {
        start_char + qual.chars().count() + 1
    } else {
        start_char
    };

    let start_byte = char_to_byte_idx(sql, replace_start_char);
    let end_byte = char_to_byte_idx(sql, cursor_char);

    let mut out = String::with_capacity(sql.len() + insert_text.len());
    out.push_str(&sql[..start_byte]);
    out.push_str(insert_text);
    out.push_str(&sql[end_byte..]);

    let new_cursor = replace_start_char + insert_text.chars().count();
    (out, new_cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tables() -> Vec<TableInfo> {
        vec![
            TableInfo {
                schema: "public".into(),
                name: "users".into(),
                estimated_rows: 100,
                has_primary_key: true,
            },
            TableInfo {
                schema: "public".into(),
                name: "orders".into(),
                estimated_rows: 250,
                has_primary_key: true,
            },
        ]
    }

    fn sample_columns() -> HashMap<String, Vec<ColumnInfo>> {
        let mut map = HashMap::new();
        map.insert(
            "users".to_string(),
            vec![
                ColumnInfo {
                    name: "id".into(),
                    data_type: "int".into(),
                    is_primary_key: true,
                    is_numeric: true,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "email".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
            ],
        );
        map.insert(
            "orders".to_string(),
            vec![
                ColumnInfo {
                    name: "total_amount".into(),
                    data_type: "decimal(18,2)".into(),
                    is_primary_key: false,
                    is_numeric: true,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "user_id".into(),
                    data_type: "int".into(),
                    is_primary_key: false,
                    is_numeric: true,
                    ..Default::default()
                },
            ],
        );
        map
    }

    #[test]
    fn suggests_explain_and_limit_keywords() {
        let sql = "exp";
        let items = suggest(sql, sql.chars().count(), &sample_tables(), &sample_columns(), 8);
        assert!(items.iter().any(|i| i.label == "EXPLAIN"));
        assert!(items.iter().any(|i| i.label == "EXPLAIN ANALYZE"));

        let sql2 = "SELECT * FROM users lim";
        let items2 = suggest(
            sql2,
            sql2.chars().count(),
            &sample_tables(),
            &sample_columns(),
            8,
        );
        assert!(items2.iter().any(|i| i.label == "LIMIT"));
    }

    #[test]
    fn suggests_table_names_after_from() {
        let sql = "SELECT * FROM us";
        let items = suggest(sql, sql.chars().count(), &sample_tables(), &sample_columns(), 8);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, CompletionKind::Table);
        assert_eq!(items[0].label, "users");
    }

    #[test]
    fn suggests_columns_for_referenced_table_and_alias() {
        let sql = "SELECT u.em FROM users u";
        let cursor = "SELECT u.em".chars().count();
        let items = suggest(sql, cursor, &sample_tables(), &sample_columns(), 8);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, CompletionKind::Column);
        assert_eq!(items[0].label, "email");

        let (updated, new_cursor) = apply_completion(sql, cursor, &items[0].insert_text);
        assert_eq!(updated, "SELECT u.email FROM users u");
        assert_eq!(new_cursor, "SELECT u.email".chars().count());
    }

    #[test]
    fn extracts_multiple_tables_with_as_alias() {
        let refs = extract_referenced_tables(
            "SELECT * FROM orders AS o LEFT JOIN users u ON u.id = o.user_id",
        );
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].name, "orders");
        assert_eq!(refs[0].alias.as_deref(), Some("o"));
        assert_eq!(refs[1].name, "users");
        assert_eq!(refs[1].alias.as_deref(), Some("u"));
    }

    #[test]
    fn suggests_columns_from_from_clause_after_cursor() {
        let mut cols = HashMap::new();
        cols.insert(
            "user".to_string(),
            vec![
                ColumnInfo {
                    name: "id".into(),
                    data_type: "bigint".into(),
                    is_primary_key: true,
                    is_numeric: true,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "name".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "phone".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
                ColumnInfo {
                    name: "alt_phone".into(),
                    data_type: "varchar".into(),
                    is_primary_key: false,
                    is_numeric: false,
                    ..Default::default()
                },
            ],
        );
        let tables = vec![TableInfo {
            schema: "public".into(),
            name: "user".into(),
            estimated_rows: 10,
            has_primary_key: true,
        }];
        let sql = "SELECT id, name, pho FROM user LIMIT 50";
        let cursor = "SELECT id, name, pho".chars().count();
        let items = suggest(sql, cursor, &tables, &cols, 8);
        assert!(items.len() >= 2);
        assert_eq!(items[0].kind, CompletionKind::Column);
        assert_eq!(items[0].label, "phone");
        assert_eq!(items[1].label, "alt_phone");
    }

    #[test]
    fn matches_columns_case_insensitive_table_and_substring() {
        let mut cols = HashMap::new();
        cols.insert(
            "user".to_string(),
            vec![ColumnInfo {
                name: "phone_number".into(),
                data_type: "varchar".into(),
                is_primary_key: false,
                is_numeric: false,
                ..Default::default()
            }],
        );
        let tables = vec![TableInfo {
            schema: "public".into(),
            name: "user".into(),
            estimated_rows: 10,
            has_primary_key: true,
        }];
        let sql = "SELECT num FROM USER LIMIT 10";
        let cursor = "SELECT num".chars().count();
        let items = suggest(sql, cursor, &tables, &cols, 8);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, CompletionKind::Column);
        assert_eq!(items[0].label, "phone_number");
    }

    #[test]
    fn auto_suggest_suppresses_exact_valid_matches() {
        let tables = sample_tables();
        let cols = sample_columns();

        // Incomplete prefix -> auto suggest ON
        let sel_part = suggest("sel", 3, &tables, &cols, 8);
        assert!(should_auto_suggest("sel", &sel_part));

        // Complete valid keyword -> auto suggest OFF
        let sel_full = suggest("SELECT", 6, &tables, &cols, 8);
        assert!(!should_auto_suggest("SELECT", &sel_full));

        // Complete valid table name -> auto suggest OFF
        let tbl_full = suggest("SELECT * FROM users", 19, &tables, &cols, 8);
        assert!(!should_auto_suggest("users", &tbl_full));

        // After dot `u.` -> always auto suggest ON
        let after_dot = suggest("SELECT u. FROM users u", 9, &tables, &cols, 8);
        assert!(should_auto_suggest("u.", &after_dot));

        // Single char prefix -> auto suggest OFF
        let one_char = suggest("s", 1, &tables, &cols, 8);
        assert!(!should_auto_suggest("s", &one_char));
    }
}
