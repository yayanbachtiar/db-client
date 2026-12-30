//! Dialect-aware SQL statement splitter and cursor-based statement locator.
//!
//! Splits multi-statement SQL scripts on `;` while ignoring semicolons inside:
//! - single-quoted strings (`'...'`, with `''` and `\'` escapes)
//! - double-quoted identifiers/strings (`"..."`, with `""` and `\"` escapes)
//! - MySQL backtick identifiers (`` `...` ``, with `` `` `` escapes)
//! - line comments (`-- ...` and `# ...`)
//! - block comments (`/* ... */`)
//! - PostgreSQL dollar-quoted strings (`$$...$$` and `$tag$...$tag$`)

/// A single non-empty SQL statement extracted from a larger script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlStatement {
    /// Byte offset (inclusive) of the trimmed statement start in the original SQL.
    pub start_byte: usize,
    /// Byte offset (exclusive) of the trimmed statement end in the original SQL.
    pub end_byte: usize,
    /// Char offset (inclusive) of the trimmed statement start in the original SQL.
    pub start_char: usize,
    /// Char offset (exclusive) of the trimmed statement end in the original SQL.
    pub end_char: usize,
    /// Trimmed statement text without the trailing `;`.
    pub text: String,
    /// 1-based line number where the trimmed statement begins.
    pub start_line: usize,
    /// Raw span (char offsets) from after the previous delimiter up to and including `;`.
    pub span_start_char: usize,
    pub span_end_char: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LexState {
    Normal,
    SingleQuote,
    DoubleQuote,
    Backtick,
    LineComment,
    BlockComment,
    DollarQuote(String),
}

fn byte_to_char_idx(s: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(s.len());
    s[..clamped].chars().count()
}

fn line_number_at(s: &str, byte_idx: usize) -> usize {
    let clamped = byte_idx.min(s.len());
    s[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Checks whether a slice starting with `$` begins a valid PostgreSQL dollar-quote tag
/// like `$$` or `$tag$`. Returns the full tag string if matched.
fn parse_dollar_tag(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(b'$') {
        return None;
    }
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'$' {
            return Some(&s[..=i]);
        }
        let valid = if i == 1 {
            b.is_ascii_alphabetic() || b == b'_'
        } else {
            b.is_ascii_alphanumeric() || b == b'_'
        };
        if !valid {
            return None;
        }
        i += 1;
    }
    None
}

/// Strips leading comments and whitespace from `segment`, returning `(trim_start_offset, trim_end_offset)`
/// relative to `segment`, or `None` if the segment contains only whitespace/comments.
fn trim_sql_segment(segment: &str) -> Option<(usize, usize)> {
    let bytes = segment.as_bytes();
    let len = bytes.len();
    let mut start = 0;

    while start < len {
        // Skip whitespace
        if bytes[start].is_ascii_whitespace() {
            start += 1;
            continue;
        }
        // Skip `--` line comment
        if start + 1 < len && bytes[start] == b'-' && bytes[start + 1] == b'-' {
            start += 2;
            while start < len && bytes[start] != b'\n' {
                start += 1;
            }
            continue;
        }
        // Skip `#` line comment (MySQL)
        if bytes[start] == b'#' {
            start += 1;
            while start < len && bytes[start] != b'\n' {
                start += 1;
            }
            continue;
        }
        // Skip `/* ... */` block comment
        if start + 1 < len && bytes[start] == b'/' && bytes[start + 1] == b'*' {
            start += 2;
            while start + 1 < len && !(bytes[start] == b'*' && bytes[start + 1] == b'/') {
                start += 1;
            }
            start = (start + 2).min(len);
            continue;
        }
        break;
    }

    if start >= len {
        return None;
    }

    // Trim trailing whitespace (keep any trailing comments inside the statement? better trim trailing whitespace only)
    let mut end = len;
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }

    if start >= end {
        None
    } else {
        Some((start, end))
    }
}

/// Splits a SQL script into individual executable statements delimited by `;`.
pub fn split_statements(sql: &str) -> Vec<SqlStatement> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut state = LexState::Normal;
    let mut out = Vec::new();
    let mut seg_start_byte = 0;
    let mut i = 0;

    let push_segment = |out: &mut Vec<SqlStatement>, seg_start: usize, seg_end: usize, delim_end: usize| {
        let segment = &sql[seg_start..seg_end];
        if let Some((rel_s, rel_e)) = trim_sql_segment(segment) {
            let start_byte = seg_start + rel_s;
            let end_byte = seg_start + rel_e;
            let text = sql[start_byte..end_byte].to_string();
            if !text.is_empty() {
                out.push(SqlStatement {
                    start_byte,
                    end_byte,
                    start_char: byte_to_char_idx(sql, start_byte),
                    end_char: byte_to_char_idx(sql, end_byte),
                    text,
                    start_line: line_number_at(sql, start_byte),
                    span_start_char: byte_to_char_idx(sql, seg_start),
                    span_end_char: byte_to_char_idx(sql, delim_end),
                });
            }
        }
    };

    while i < len {
        let b = bytes[i];
        match &state {
            LexState::Normal => {
                if b == b';' {
                    push_segment(&mut out, seg_start_byte, i, i + 1);
                    i += 1;
                    seg_start_byte = i;
                    continue;
                }
                if b == b'\'' {
                    state = LexState::SingleQuote;
                    i += 1;
                    continue;
                }
                if b == b'"' {
                    state = LexState::DoubleQuote;
                    i += 1;
                    continue;
                }
                if b == b'`' {
                    state = LexState::Backtick;
                    i += 1;
                    continue;
                }
                if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
                    state = LexState::LineComment;
                    i += 2;
                    continue;
                }
                if b == b'#' {
                    state = LexState::LineComment;
                    i += 1;
                    continue;
                }
                if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    state = LexState::BlockComment;
                    i += 2;
                    continue;
                }
                if b == b'$'
                    && let Some(tag) = parse_dollar_tag(&sql[i..])
                {
                    let tag_len = tag.len();
                    state = LexState::DollarQuote(tag.to_string());
                    i += tag_len;
                    continue;
                }
                i += 1;
            }
            LexState::SingleQuote => {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b == b'\'' {
                    if i + 1 < len && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    state = LexState::Normal;
                }
                i += 1;
            }
            LexState::DoubleQuote => {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    if i + 1 < len && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    state = LexState::Normal;
                }
                i += 1;
            }
            LexState::Backtick => {
                if b == b'`' {
                    if i + 1 < len && bytes[i + 1] == b'`' {
                        i += 2;
                        continue;
                    }
                    state = LexState::Normal;
                }
                i += 1;
            }
            LexState::LineComment => {
                if b == b'\n' {
                    state = LexState::Normal;
                }
                i += 1;
            }
            LexState::BlockComment => {
                if b == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    state = LexState::Normal;
                    i += 2;
                    continue;
                }
                i += 1;
            }
            LexState::DollarQuote(tag) => {
                if sql[i..].starts_with(tag.as_str()) {
                    i += tag.len();
                    state = LexState::Normal;
                    continue;
                }
                i += 1;
            }
        }
    }

    if seg_start_byte < len {
        push_segment(&mut out, seg_start_byte, len, len);
    }

    out
}

/// Returns the single SQL statement that the cursor is currently inside (TablePlus-style).
///
/// Edge cases:
/// - Cursor right after a `;` (same line, before next statement) selects the statement that ended.
/// - Cursor inside a comment/blank block immediately above a statement selects that statement.
/// - Cursor after the very last statement selects the last statement.
pub fn statement_at_cursor(sql: &str, cursor_char: usize) -> Option<SqlStatement> {
    let stmts = split_statements(sql);
    if stmts.is_empty() {
        return None;
    }
    if stmts.len() == 1 {
        return stmts.into_iter().next();
    }

    let cursor = cursor_char.min(sql.chars().count());

    // 1. Direct hit inside a statement's trimmed body (or right before/after its semicolon).
    for stmt in &stmts {
        if cursor >= stmt.start_char && cursor <= stmt.end_char {
            return Some(stmt.clone());
        }
    }

    // 2. Hit inside a statement's raw span (leading comments/whitespace up to its `;`).
    for stmt in &stmts {
        if cursor >= stmt.span_start_char && cursor <= stmt.span_end_char {
            // If cursor is on the exact same line right after `;` of the previous statement,
            // prefer the previous statement (handled naturally because span_end_char includes `;`).
            return Some(stmt.clone());
        }
    }

    // 3. Cursor is in trailing whitespace/comments after the final statement.
    stmts.last().cloned()
}

/// Returns the 1-based index, total statement count, and the active statement at `cursor_char`.
pub fn statement_with_index_at_cursor(
    sql: &str,
    cursor_char: usize,
) -> Option<(usize, usize, SqlStatement)> {
    let stmts = split_statements(sql);
    let total = stmts.len();
    if total == 0 {
        return None;
    }
    let active = statement_at_cursor(sql, cursor_char)?;
    let idx = stmts
        .iter()
        .position(|s| s.start_byte == active.start_byte && s.end_byte == active.end_byte)
        .unwrap_or(0)
        + 1;
    Some((idx, total, active))
}

/// Returns a compact single-line preview of a SQL statement for summaries and status bars.
pub fn statement_preview(stmt_sql: &str, max_chars: usize) -> String {
    let trimmed = match trim_sql_segment(stmt_sql) {
        Some((s, e)) => &stmt_sql[s..e],
        None => return String::new(),
    };
    let collapsed = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    if max_chars == 0 || collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let head: String = collapsed.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

/// Returns the leading uppercase SQL keyword of a statement (skipping comments/whitespace).
pub fn leading_keyword(stmt_sql: &str) -> String {
    let trimmed = match trim_sql_segment(stmt_sql) {
        Some((s, e)) => &stmt_sql[s..e],
        None => return String::new(),
    };
    trimmed
        .split(|c: char| c.is_whitespace() || c == '(' || c == ';')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase()
}

/// Returns true if the statement starts an explicit transaction (`START TRANSACTION` / `BEGIN`).
pub fn is_transaction_start(stmt_sql: &str) -> bool {
    let kw = leading_keyword(stmt_sql);
    kw == "START" || kw == "BEGIN"
}

/// Returns true if the statement ends an explicit transaction (`COMMIT` / `ROLLBACK`).
pub fn is_transaction_end(stmt_sql: &str) -> bool {
    let kw = leading_keyword(stmt_sql);
    kw == "COMMIT" || kw == "ROLLBACK"
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_TX_SCRIPT: &str = r#"START TRANSACTION;


UPDATE transaction_details
SET stylish_fee = 3604, updated_at = NOW()
WHERE id = 59683 AND transaction_id = 52903 AND stylish_id = 95 AND stylish_fee = 0;

INSERT INTO employee_fee
  (employee_id, transaction_detail_id, outlet_id, fee_amount, fee_date, status, note, is_paid, created_at, updated_at)
SELECT 95, 59683, 11, 3604, '2026-12-23 06:17:05', 'PENDING',
       'Fee dari transaksi 3271-SR-01-1-TR-20261223-0001', 0, NOW(), NOW()
WHERE NOT EXISTS (
  SELECT 1 FROM employee_fee WHERE transaction_detail_id = 59683 AND deleted_at IS NULL
);

-- 2. 3271-SR-01-1-TR-20261228-0001 (id=52967) — Blow Curly / Lian Suherti (98)
UPDATE transaction_details
SET stylish_fee = 18378, updated_at = NOW()
WHERE id = 59893 AND transaction_id = 52967 AND stylish_id = 98 AND stylish_fee = 0;

COMMIT;"#;

    #[test]
    fn splits_user_transaction_script() {
        let stmts = split_statements(USER_TX_SCRIPT);
        assert_eq!(stmts.len(), 5);
        assert_eq!(stmts[0].text, "START TRANSACTION");
        assert!(stmts[1].text.starts_with("UPDATE transaction_details"));
        assert!(stmts[2].text.starts_with("INSERT INTO employee_fee"));
        assert!(stmts[3].text.starts_with("UPDATE transaction_details"));
        assert_eq!(stmts[4].text, "COMMIT");
        assert!(is_transaction_start(&stmts[0].text));
        assert!(is_transaction_end(&stmts[4].text));
    }

    #[test]
    fn ignores_semicolons_in_strings_and_comments() {
        let sql = r#"
            SELECT 'a;b;c', "d;e", `f;g` -- comment; with; semis
            FROM items /* block; comment; */
            WHERE note = 'it\'s; fine' AND body = 'can''t; stop';
            # mysql hash comment;
            SELECT 2;
        "#;
        let stmts = split_statements(sql);
        assert_eq!(stmts.len(), 2);
        assert!(stmts[0].text.starts_with("SELECT 'a;b;c'"));
        assert_eq!(stmts[1].text, "SELECT 2");
    }

    #[test]
    fn ignores_semicolons_in_postgres_dollar_quotes() {
        let sql = "SELECT $tag$hello; world;$tag$; SELECT 42;";
        let stmts = split_statements(sql);
        assert_eq!(stmts.len(), 2);
        assert_eq!(stmts[0].text, "SELECT $tag$hello; world;$tag$");
        assert_eq!(stmts[1].text, "SELECT 42");
    }

    #[test]
    fn cursor_selects_statement_tableplus_style() {
        let sql = "SELECT 1;\nSELECT 2;\nSELECT 3;";
        // On first line
        assert_eq!(statement_at_cursor(sql, 0).unwrap().text, "SELECT 1");
        assert_eq!(statement_at_cursor(sql, 8).unwrap().text, "SELECT 1");
        assert_eq!(statement_at_cursor(sql, 9).unwrap().text, "SELECT 1");
        // On second line
        assert_eq!(statement_at_cursor(sql, 12).unwrap().text, "SELECT 2");
        // On third line & end
        assert_eq!(statement_at_cursor(sql, 22).unwrap().text, "SELECT 3");
        assert_eq!(statement_at_cursor(sql, sql.chars().count()).unwrap().text, "SELECT 3");
    }

    #[test]
    fn cursor_inside_user_script_picks_only_that_statement() {
        let idx_insert = USER_TX_SCRIPT.find("WHERE NOT EXISTS").unwrap();
        let cursor_char = USER_TX_SCRIPT[..idx_insert].chars().count();
        let stmt = statement_at_cursor(USER_TX_SCRIPT, cursor_char).unwrap();
        assert!(stmt.text.starts_with("INSERT INTO employee_fee"));
        assert!(!stmt.text.contains("START TRANSACTION"));
        assert!(!stmt.text.contains("COMMIT"));
    }

    #[test]
    fn handles_empty_and_comment_only_scripts() {
        assert!(split_statements("").is_empty());
        assert!(split_statements("   \n\n  ").is_empty());
        assert!(split_statements("-- just a comment;\n/* another */").is_empty());
        assert!(statement_at_cursor("  -- nothing here", 5).is_none());
    }

    #[test]
    fn statement_index_and_preview_work() {
        let idx_insert = USER_TX_SCRIPT.find("WHERE NOT EXISTS").unwrap();
        let cursor_char = USER_TX_SCRIPT[..idx_insert].chars().count();
        let (idx, total, stmt) = statement_with_index_at_cursor(USER_TX_SCRIPT, cursor_char).unwrap();
        assert_eq!(idx, 3);
        assert_eq!(total, 5);
        let preview = statement_preview(&stmt.text, 32);
        assert!(preview.starts_with("INSERT INTO employee_fee"));
        assert!(preview.chars().count() <= 32);
        assert!(!preview.contains('\n'));
    }
}
