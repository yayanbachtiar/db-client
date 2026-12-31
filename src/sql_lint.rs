//! Lightweight, zero-dependency pre-run SQL diagnostics for the SQL Editor.
//! Detects high-signal syntax and safety issues locally before hitting the database.

use crate::sql_script::split_statements;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintSeverity {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlDiagnostic {
    pub line: usize, // 1-indexed
    pub severity: LintSeverity,
    pub code: &'static str,
    pub message: String,
}

/// Analyzes SQL text locally and returns deterministic, high-signal diagnostics.
/// When `is_production` is true, flags `SELECT` queries missing a `LIMIT` clause.
pub fn lint_sql(sql: &str, is_production: bool) -> Vec<SqlDiagnostic> {
    let mut diags = Vec::new();
    if sql.trim().is_empty() {
        return diags;
    }

    // 1. Check unclosed quotes, block comments, and unbalanced parentheses.
    let bytes = sql.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut paren_depth: i32 = 0;
    let mut last_open_paren_line = 1usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        // Line comment --
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment /* ... */
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let start_line = line;
            i += 2;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                diags.push(SqlDiagnostic {
                    line: start_line,
                    severity: LintSeverity::Error,
                    code: "unclosed_comment",
                    message: "Unclosed /* block comment".into(),
                });
            }
            continue;
        }
        // Single-quoted string literal
        if b == b'\'' {
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                diags.push(SqlDiagnostic {
                    line: start_line,
                    severity: LintSeverity::Error,
                    code: "unclosed_string",
                    message: "Unclosed single-quoted string literal".into(),
                });
            }
            continue;
        }
        // Double-quoted identifier
        if b == b'"' {
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'"' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                diags.push(SqlDiagnostic {
                    line: start_line,
                    severity: LintSeverity::Error,
                    code: "unclosed_ident",
                    message: "Unclosed double-quoted identifier".into(),
                });
            }
            continue;
        }
        if b == b'(' {
            if paren_depth == 0 {
                last_open_paren_line = line;
            }
            paren_depth += 1;
        } else if b == b')' {
            paren_depth -= 1;
            if paren_depth < 0 {
                diags.push(SqlDiagnostic {
                    line,
                    severity: LintSeverity::Error,
                    code: "unmatched_paren",
                    message: "Unexpected closing parenthesis ')'".into(),
                });
                paren_depth = 0;
            }
        }
        i += 1;
    }
    if paren_depth > 0 {
        diags.push(SqlDiagnostic {
            line: last_open_paren_line,
            severity: LintSeverity::Error,
            code: "unclosed_paren",
            message: format!("{paren_depth} unclosed opening parenthesis '('"),
        });
    }

    // 2. Per-statement semantic/safety heuristics.
    for stmt in split_statements(sql) {
        let start_line = line_at_char(sql, stmt.start_char);
        let upper = stmt.text.to_ascii_uppercase();
        let kw = crate::sql_script::leading_keyword(&stmt.text);

        // Trailing comma before FROM / WHERE / GROUP / ORDER
        for clause in [" FROM ", "\nFROM ", " WHERE ", "\nWHERE ", " GROUP BY ", " ORDER BY "] {
            if let Some(pos) = upper.find(clause) {
                let before = upper[..pos].trim_end();
                if before.ends_with(',') {
                    diags.push(SqlDiagnostic {
                        line: start_line,
                        severity: LintSeverity::Warn,
                        code: "trailing_comma",
                        message: format!("Trailing comma before {}", clause.trim()),
                    });
                    break;
                }
            }
        }

        // Destructive SQL warnings (mirrors modal guard)
        if matches!(kw.as_str(), "DROP" | "TRUNCATE") {
            diags.push(SqlDiagnostic {
                line: start_line,
                severity: LintSeverity::Warn,
                code: "destructive_ddl",
                message: format!("{kw} is destructive and will require confirmation"),
            });
        } else if matches!(kw.as_str(), "DELETE" | "UPDATE") && !contains_word(&upper, "WHERE") {
            diags.push(SqlDiagnostic {
                line: start_line,
                severity: LintSeverity::Warn,
                code: "missing_where",
                message: format!("{kw} without WHERE clause affects all rows"),
            });
        }

        // Production safety hints
        if is_production && kw == "SELECT" {
            let is_aggregate_only = contains_word(&upper, "COUNT(")
                && !contains_word(&upper, "GROUP");
            if !contains_word(&upper, "LIMIT") && !contains_word(&upper, "FETCH") && !is_aggregate_only {
                diags.push(SqlDiagnostic {
                    line: start_line,
                    severity: LintSeverity::Info,
                    code: "prod_no_limit",
                    message: "Production SELECT without LIMIT may scan many rows".into(),
                });
            }
        }
    }

    diags
}

fn line_at_char(sql: &str, target_char: usize) -> usize {
    sql.chars()
        .take(target_char)
        .filter(|c| *c == '\n')
        .count()
        + 1
}

fn contains_word(haystack: &str, word: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = haystack[start..].find(word) {
        let idx = start + rel;
        let end = idx + word.len();
        let left_ok = idx == 0 || !haystack.as_bytes()[idx - 1].is_ascii_alphanumeric();
        let right_ok = word.ends_with('(')
            || end >= haystack.len()
            || !haystack.as_bytes()[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_unclosed_string_comment_and_parens() {
        let d1 = lint_sql("SELECT 'oops", false);
        assert!(d1.iter().any(|d| d.code == "unclosed_string"));

        let d2 = lint_sql("/* unclosed comment SELECT 1", false);
        assert!(d2.iter().any(|d| d.code == "unclosed_comment"));

        let d3 = lint_sql("SELECT COUNT(* FROM orders", false);
        assert!(d3.iter().any(|d| d.code == "unclosed_paren"));
    }

    #[test]
    fn flags_trailing_comma_and_missing_where() {
        let d1 = lint_sql("SELECT id, name, FROM users;", false);
        assert!(d1.iter().any(|d| d.code == "trailing_comma"));

        let d2 = lint_sql("DELETE FROM sessions;", false);
        assert!(d2.iter().any(|d| d.code == "missing_where"));

        let d3 = lint_sql("DELETE FROM sessions WHERE expired = true;", false);
        assert!(!d3.iter().any(|d| d.code == "missing_where"));
    }

    #[test]
    fn warns_on_production_select_without_limit_only() {
        let prod = lint_sql("SELECT * FROM orders;", true);
        assert!(prod.iter().any(|d| d.code == "prod_no_limit"));

        let limited = lint_sql("SELECT * FROM orders LIMIT 50;", true);
        assert!(!limited.iter().any(|d| d.code == "prod_no_limit"));

        let local = lint_sql("SELECT * FROM orders;", false);
        assert!(!local.iter().any(|d| d.code == "prod_no_limit"));
    }
}
