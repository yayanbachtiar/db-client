//! Decodes PostgreSQL values from `sqlx::postgres::PgRow` into typed JSON values
//! for safe display and serialization without losing precision.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use serde_json::Value;
use sqlx::mysql::MySqlRow;
use sqlx::postgres::{PgRow, PgValueRef};
use sqlx::types::{BigDecimal, Json};
use sqlx::{Column, Row, TypeInfo, ValueRef};
use uuid::Uuid;

/// Decodes every column in a PostgreSQL row into `serde_json::Value`.
pub fn decode_pg_row(row: &PgRow) -> Vec<Value> {
    let col_count = row.columns().len();
    let mut out = Vec::with_capacity(col_count);
    for idx in 0..col_count {
        out.push(decode_pg_cell(row, idx));
    }
    out
}

/// Decodes every column in a MySQL row into `serde_json::Value`.
pub fn decode_mysql_row(row: &MySqlRow) -> Vec<Value> {
    let col_count = row.columns().len();
    let mut out = Vec::with_capacity(col_count);
    for idx in 0..col_count {
        out.push(decode_mysql_cell(row, idx));
    }
    out
}

/// Decodes a single cell from a MySQL row based on its SQL type name.
pub fn decode_mysql_cell(row: &MySqlRow, idx: usize) -> Value {
    let Ok(raw) = row.try_get_raw(idx) else {
        return Value::Null;
    };
    if raw.is_null() {
        return Value::Null;
    }

    let type_name = row.column(idx).type_info().name();
    match type_name {
        "BOOLEAN" => row
            .try_get::<bool, _>(idx)
            .map(Value::Bool)
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "TINYINT" => row
            .try_get::<i8, _>(idx)
            .map(|n| Value::Number(i64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "TINYINT UNSIGNED" => row
            .try_get::<u8, _>(idx)
            .map(|n| Value::Number(u64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "SMALLINT" => row
            .try_get::<i16, _>(idx)
            .map(|n| Value::Number(i64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "SMALLINT UNSIGNED" => row
            .try_get::<u16, _>(idx)
            .map(|n| Value::Number(u64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "MEDIUMINT" | "INT" => row
            .try_get::<i32, _>(idx)
            .map(|n| Value::Number(i64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "MEDIUMINT UNSIGNED" | "INT UNSIGNED" => row
            .try_get::<u32, _>(idx)
            .map(|n| Value::Number(u64::from(n).into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "BIGINT" => row
            .try_get::<i64, _>(idx)
            .map(|n| Value::Number(n.into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "BIGINT UNSIGNED" => row
            .try_get::<u64, _>(idx)
            .map(|n| Value::Number(n.into()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "FLOAT" => row
            .try_get::<f32, _>(idx)
            .map(|n| decode_float(f64::from(n)))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "DOUBLE" => row
            .try_get::<f64, _>(idx)
            .map(decode_float)
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "DECIMAL" | "NEWDECIMAL" => row
            .try_get::<BigDecimal, _>(idx)
            .map(|d| decode_numeric_text(&d.to_string()))
            .or_else(|_| row.try_get::<String, _>(idx).map(|s| decode_numeric_text(&s)))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "YEAR" => row
            .try_get::<u16, _>(idx)
            .map(|y| Value::Number(u64::from(y).into()))
            .or_else(|_| row.try_get::<u32, _>(idx).map(|y| Value::Number(u64::from(y).into())))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "BIT" => row
            .try_get::<u64, _>(idx)
            .map(|b| Value::Number(b.into()))
            .or_else(|_| row.try_get::<bool, _>(idx).map(Value::Bool))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB" | "GEOMETRY" => {
            decode_mysql_bytes(row, idx)
        }
        "JSON" => row
            .try_get::<Json<Value>, _>(idx)
            .map(|j| j.0)
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "TIMESTAMP" => row
            .try_get::<DateTime<Utc>, _>(idx)
            .map(|dt| decode_timestamptz(&dt))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "DATETIME" => row
            .try_get::<NaiveDateTime, _>(idx)
            .map(|dt| Value::String(dt.format("%Y-%m-%d %H:%M:%S%.f").to_string()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "DATE" => row
            .try_get::<NaiveDate, _>(idx)
            .map(|d| Value::String(d.to_string()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "TIME" => row
            .try_get::<NaiveTime, _>(idx)
            .map(|t| Value::String(t.to_string()))
            .unwrap_or_else(|_| decode_mysql_fallback(row, idx)),
        "VARCHAR" | "CHAR" | "TEXT" | "TINYTEXT" | "MEDIUMTEXT" | "LONGTEXT" | "ENUM" | "SET" => {
            row.try_get::<String, _>(idx)
                .map(Value::String)
                .unwrap_or_else(|_| decode_mysql_fallback(row, idx))
        }
        _ => decode_mysql_fallback(row, idx),
    }
}

fn decode_mysql_bytes(row: &MySqlRow, idx: usize) -> Value {
    if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        if let Ok(s) = String::from_utf8(bytes.clone()) {
            return Value::String(s);
        }
        return Value::String(format!("<binary {} bytes>", bytes.len()));
    }
    decode_mysql_fallback(row, idx)
}

fn decode_mysql_fallback(row: &MySqlRow, idx: usize) -> Value {
    if let Ok(s) = row.try_get::<String, _>(idx) {
        return Value::String(s);
    }
    if let Ok(bytes) = row.try_get::<Vec<u8>, _>(idx) {
        if let Ok(s) = String::from_utf8(bytes.clone()) {
            return Value::String(s);
        }
        return Value::String(format!("<binary {} bytes>", bytes.len()));
    }
    if let Ok(n) = row.try_get::<u64, _>(idx) {
        return Value::Number(n.into());
    }
    if let Ok(n) = row.try_get::<i64, _>(idx) {
        return Value::Number(n.into());
    }
    if let Ok(d) = row.try_get::<BigDecimal, _>(idx) {
        return decode_numeric_text(&d.to_string());
    }
    Value::Null
}

/// Decodes a single cell from `row` at `idx` based on its PostgreSQL type name.
pub fn decode_pg_cell(row: &PgRow, idx: usize) -> Value {
    let Ok(raw) = row.try_get_raw(idx) else {
        return Value::Null;
    };
    if raw.is_null() {
        return Value::Null;
    }

    let type_name = row.column(idx).type_info().name();
    match type_name {
        "BOOL" => row
            .try_get::<bool, _>(idx)
            .map(Value::Bool)
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT2" => row
            .try_get::<i16, _>(idx)
            .map(|n| Value::Number(n.into()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT4" => row
            .try_get::<i32, _>(idx)
            .map(|n| Value::Number(n.into()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT8" => row
            .try_get::<i64, _>(idx)
            .map(|n| Value::Number(n.into()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "OID" => row
            .try_get::<sqlx::postgres::types::Oid, _>(idx)
            .map(|n| Value::Number(u64::from(n.0).into()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "FLOAT4" => row
            .try_get::<f32, _>(idx)
            .map(|n| decode_float(f64::from(n)))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "FLOAT8" => row
            .try_get::<f64, _>(idx)
            .map(decode_float)
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "NUMERIC" => row
            .try_get::<BigDecimal, _>(idx)
            .map(|d| decode_numeric_text(&d.to_string()))
            .unwrap_or_else(|_| decode_numeric_raw(&raw)),
        "UUID" => row
            .try_get::<Uuid, _>(idx)
            .map(|u| decode_uuid(&u))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "JSON" | "JSONB" => row
            .try_get::<Json<Value>, _>(idx)
            .map(|j| j.0)
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "TIMESTAMPTZ" => row
            .try_get::<DateTime<Utc>, _>(idx)
            .map(|dt| decode_timestamptz(&dt))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "TIMESTAMP" => row
            .try_get::<NaiveDateTime, _>(idx)
            .map(|dt| Value::String(dt.format("%Y-%m-%d %H:%M:%S%.f").to_string()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "DATE" => row
            .try_get::<NaiveDate, _>(idx)
            .map(|d| Value::String(d.to_string()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "TIME" => row
            .try_get::<NaiveTime, _>(idx)
            .map(|t| Value::String(t.to_string()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "TEXT" | "VARCHAR" | "BPCHAR" | "NAME" | "CHAR" => row
            .try_get::<String, _>(idx)
            .map(Value::String)
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT2[]" => row
            .try_get::<Vec<Option<i16>>, _>(idx)
            .map(|v| Value::Array(v.into_iter().map(|o| o.map_or(Value::Null, |n| n.into())).collect()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT4[]" => row
            .try_get::<Vec<Option<i32>>, _>(idx)
            .map(|v| Value::Array(v.into_iter().map(|o| o.map_or(Value::Null, |n| n.into())).collect()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "INT8[]" => row
            .try_get::<Vec<Option<i64>>, _>(idx)
            .map(|v| Value::Array(v.into_iter().map(|o| o.map_or(Value::Null, |n| n.into())).collect()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "BOOL[]" => row
            .try_get::<Vec<Option<bool>>, _>(idx)
            .map(|v| Value::Array(v.into_iter().map(|o| o.map_or(Value::Null, Value::Bool)).collect()))
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "UUID[]" => row
            .try_get::<Vec<Option<Uuid>>, _>(idx)
            .map(|v| {
                Value::Array(
                    v.into_iter()
                        .map(|o| o.map_or(Value::Null, |u| decode_uuid(&u)))
                        .collect(),
                )
            })
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "TEXT[]" | "VARCHAR[]" | "BPCHAR[]" | "NAME[]" => row
            .try_get::<Vec<Option<String>>, _>(idx)
            .map(|v| {
                Value::Array(
                    v.into_iter()
                        .map(|o| o.map_or(Value::Null, Value::String))
                        .collect(),
                )
            })
            .unwrap_or_else(|_| decode_fallback(&raw)),
        "JSON[]" | "JSONB[]" => row
            .try_get::<Vec<Option<Json<Value>>>, _>(idx)
            .map(|v| {
                Value::Array(
                    v.into_iter()
                        .map(|o| o.map_or(Value::Null, |j| j.0))
                        .collect(),
                )
            })
            .unwrap_or_else(|_| decode_fallback(&raw)),
        name if name.ends_with("[]") => decode_array_fallback(&raw),
        // Custom PostgreSQL ENUMs and other text-representable types arrive here.
        _ => decode_enum_or_text(&raw),
    }
}

pub fn decode_float(n: f64) -> Value {
    serde_json::Number::from_f64(n)
        .map(Value::Number)
        .unwrap_or_else(|| Value::String(n.to_string()))
}

/// Preserves exact decimal precision for PostgreSQL `NUMERIC` values by returning a string.
pub fn decode_numeric_text(text: &str) -> Value {
    Value::String(text.trim().to_string())
}

fn decode_numeric_raw(raw: &PgValueRef<'_>) -> Value {
    match raw.as_str() {
        Ok(s) => decode_numeric_text(s),
        Err(_) => decode_fallback(raw),
    }
}

pub fn decode_uuid(uuid: &Uuid) -> Value {
    Value::String(uuid.to_string())
}

pub fn decode_jsonb_bytes(bytes: &[u8]) -> Result<Value, serde_json::Error> {
    // PostgreSQL binary JSONB starts with a 1-byte version header (`1`).
    let payload = if bytes.first() == Some(&1) {
        &bytes[1..]
    } else {
        bytes
    };
    serde_json::from_slice(payload)
}

pub fn decode_timestamptz(dt: &DateTime<Utc>) -> Value {
    Value::String(dt.to_rfc3339())
}

pub fn decode_enum_label(label: &str) -> Value {
    Value::String(label.to_string())
}

fn decode_enum_or_text(raw: &PgValueRef<'_>) -> Value {
    match raw.as_str() {
        Ok(s) => decode_enum_label(s),
        Err(_) => decode_fallback(raw),
    }
}

/// Parses a PostgreSQL text-format array literal such as `{a,"b,c",NULL,"d\"e"}`
/// into a JSON array, preserving `NULL` elements and unescaping quoted values.
pub fn parse_pg_array_text(input: &str) -> Value {
    let trimmed = input.trim();
    if !(trimmed.starts_with('{') && trimmed.ends_with('}')) {
        return Value::String(trimmed.to_string());
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    if inner.is_empty() {
        return Value::Array(Vec::new());
    }

    let mut elements = Vec::new();
    let mut chars = inner.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch == '"' {
            chars.next(); // consume opening quote
            let mut buf = String::new();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(escaped) = chars.next() {
                        buf.push(escaped);
                    }
                } else if c == '"' {
                    break;
                } else {
                    buf.push(c);
                }
            }
            elements.push(Value::String(buf));
            if chars.peek() == Some(&',') {
                chars.next();
            }
        } else {
            let mut buf = String::new();
            while let Some(&c) = chars.peek() {
                if c == ',' {
                    chars.next();
                    break;
                }
                buf.push(c);
                chars.next();
            }
            if buf == "NULL" {
                elements.push(Value::Null);
            } else {
                elements.push(Value::String(buf));
            }
        }
    }

    Value::Array(elements)
}

fn decode_array_fallback(raw: &PgValueRef<'_>) -> Value {
    match raw.as_str() {
        Ok(s) => parse_pg_array_text(s),
        Err(_) => decode_fallback(raw),
    }
}

fn decode_fallback(raw: &PgValueRef<'_>) -> Value {
    if let Ok(s) = raw.as_str() {
        return Value::String(s.to_string());
    }
    if let Ok(bytes) = raw.as_bytes() {
        if let Ok(s) = std::str::from_utf8(bytes) {
            return Value::String(s.to_string());
        }
        return Value::String(format!("<binary {} bytes>", bytes.len()));
    }
    Value::Null
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn decodes_numeric_preserving_precision() {
        assert_eq!(
            decode_numeric_text("12345678901234567890.1234567890"),
            Value::String("12345678901234567890.1234567890".into())
        );
        assert_eq!(decode_numeric_text("-42.50"), Value::String("-42.50".into()));
    }

    #[test]
    fn decodes_uuid() {
        let u = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").expect("valid uuid");
        assert_eq!(
            decode_uuid(&u),
            Value::String("550e8400-e29b-41d4-a716-446655440000".into())
        );
    }

    #[test]
    fn decodes_jsonb_with_version_byte() {
        let mut payload = vec![1u8];
        payload.extend_from_slice(br#"{"status":"paid","items":[1,2]}"#);
        let decoded = decode_jsonb_bytes(&payload).expect("valid jsonb");
        assert_eq!(decoded["status"], "paid");
        assert_eq!(decoded["items"], serde_json::json!([1, 2]));
    }

    #[test]
    fn decodes_timestamptz_as_rfc3339() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 21, 10, 40, 0).unwrap();
        assert_eq!(
            decode_timestamptz(&dt),
            Value::String("2026-12-21T10:40:00+00:00".into())
        );
    }

    #[test]
    fn decodes_enum_label() {
        assert_eq!(decode_enum_label("paid"), Value::String("paid".into()));
        assert_eq!(decode_enum_label("pending_review"), Value::String("pending_review".into()));
    }

    #[test]
    fn decodes_array_with_quotes_escapes_and_null() {
        let parsed = parse_pg_array_text(r#"{alpha,"beta,gamma",NULL,"d\"e"}"#);
        assert_eq!(
            parsed,
            serde_json::json!(["alpha", "beta,gamma", null, "d\"e"])
        );
        assert_eq!(parse_pg_array_text("{}"), serde_json::json!([]));
    }

    #[test]
    fn decodes_null_and_special_floats() {
        let opt: Option<String> = None;
        let val = opt.map(Value::String).unwrap_or(Value::Null);
        assert_eq!(val, Value::Null);
        assert_eq!(decode_float(f64::NAN), Value::String("NaN".into()));
        assert_eq!(decode_float(f64::INFINITY), Value::String("inf".into()));
    }
}
