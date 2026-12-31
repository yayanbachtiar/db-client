//! Local connection importers for DataGrip (`dataSources.xml`) and DBeaver (`data-sources.json` / `.dbp`).
//! Passwords are never imported or written to `connections.json`.

use serde_json::Value;

use crate::driver::{ConnectionConfig, DbKind, Environment, SslMode};
use crate::ui::fx;

/// Auto-detects XML (DataGrip) or JSON (DBeaver) and parses matching PostgreSQL/MySQL/SQLite connections.
pub fn parse_import_auto(raw: &str) -> Result<Vec<ConnectionConfig>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Paste DataGrip XML or DBeaver JSON first.".into());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let items = parse_dbeaver_json(trimmed)?;
        if items.is_empty() {
            return Err("No supported PostgreSQL/MySQL/SQLite connections found in JSON.".into());
        }
        return Ok(items);
    }
    if trimmed.contains("<data-source") || trimmed.contains("<jdbc-url") {
        let items = parse_datagrip_xml(trimmed);
        if items.is_empty() {
            return Err("No supported PostgreSQL/MySQL/SQLite data sources found in XML.".into());
        }
        return Ok(items);
    }
    Err("Unrecognized format. Paste DataGrip dataSources.xml or DBeaver data-sources.json.".into())
}

/// Parses DataGrip `dataSources.xml` snippets without requiring an external XML crate.
pub fn parse_datagrip_xml(xml: &str) -> Vec<ConnectionConfig> {
    let mut results = Vec::new();
    let mut rest = xml;
    let mut idx = 0usize;

    while let Some(start) = rest.find("<data-source") {
        let after_start = &rest[start..];
        let tag_end = match after_start.find('>') {
            Some(pos) => pos,
            None => break,
        };
        let header = &after_start[..tag_end];
        let block_end = after_start
            .find("</data-source>")
            .map(|p| p + "</data-source>".len())
            .unwrap_or(after_start.len());
        let body = &after_start[tag_end + 1..block_end.min(after_start.len())];
        rest = &after_start[block_end..];

        let name = extract_xml_attr(header, "name").unwrap_or_default();
        let jdbc_url = extract_xml_tag(body, "jdbc-url").unwrap_or_default();
        let username = extract_xml_tag(body, "user-name")
            .or_else(|| extract_xml_tag(body, "username"))
            .unwrap_or_default();

        if let Some(cfg) = build_from_jdbc_or_fields(
            &format!("import-dg-{idx}"),
            &name,
            &jdbc_url,
            None,
            None,
            None,
            &username,
            None,
        ) {
            idx += 1;
            results.push(cfg);
        }
    }

    results
}

/// Parses DBeaver `data-sources.json` (or JSON `.dbp` export).
pub fn parse_dbeaver_json(raw: &str) -> Result<Vec<ConnectionConfig>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    let mut results = Vec::new();
    let mut idx = 0usize;

    let Some(conns) = val.get("connections").and_then(Value::as_object) else {
        return Ok(results);
    };

    for (_key, entry) in conns {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let provider = entry
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let cfg = entry.get("configuration").unwrap_or(&Value::Null);
        let url = cfg.get("url").and_then(Value::as_str).unwrap_or("");
        let host = cfg.get("host").and_then(Value::as_str);
        let port = cfg.get("port").and_then(|v| {
            v.as_u64()
                .map(|n| n as u16)
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u16>().ok()))
        });
        let database = cfg.get("database").and_then(Value::as_str);
        let user = cfg.get("user").and_then(Value::as_str).unwrap_or("");

        let kind_hint = if provider.contains("postgres") || provider.contains("cockroach") {
            Some(DbKind::Postgres)
        } else if provider.contains("mysql") || provider.contains("maria") {
            Some(DbKind::Mysql)
        } else if provider.contains("sqlite") {
            Some(DbKind::Sqlite)
        } else {
            None
        };

        if let Some(parsed) = build_from_jdbc_or_fields(
            &format!("import-db-{idx}"),
            &name,
            url,
            kind_hint,
            host,
            port,
            user,
            database,
        ) {
            idx += 1;
            results.push(parsed);
        }
    }

    Ok(results)
}

#[allow(clippy::too_many_arguments)]
fn build_from_jdbc_or_fields(
    id: &str,
    name: &str,
    raw_url: &str,
    kind_hint: Option<DbKind>,
    host_override: Option<&str>,
    port_override: Option<u16>,
    user: &str,
    db_override: Option<&str>,
) -> Option<ConnectionConfig> {
    let cleaned_url = raw_url.trim().strip_prefix("jdbc:").unwrap_or(raw_url.trim());

    let (kind, host, port, database, url_user, ssl_mode) = if !cleaned_url.is_empty() {
        if let Some((k, h, p, d, u, _pw)) = fx::parse_connection_url(cleaned_url) {
            let ssl = fx::parse_ssl_mode_from_url(cleaned_url).unwrap_or(SslMode::Prefer);
            (k, h, p, d, u, ssl)
        } else if let Some(path) = cleaned_url.strip_prefix("sqlite:") {
            let db = path.trim_start_matches("//").trim().to_string();
            (DbKind::Sqlite, String::new(), 0, db, String::new(), SslMode::Disable)
        } else if let Some(k) = kind_hint {
            let h = host_override.unwrap_or("localhost").trim().to_string();
            let p = port_override.unwrap_or_else(|| k.default_port());
            let d = db_override.unwrap_or("").trim().to_string();
            (k, h, p, d, String::new(), SslMode::Prefer)
        } else {
            return None;
        }
    } else if let Some(k) = kind_hint {
        let h = host_override.unwrap_or(if k == DbKind::Sqlite { "" } else { "localhost" }).trim().to_string();
        let p = port_override.unwrap_or_else(|| k.default_port());
        let d = db_override.unwrap_or("").trim().to_string();
        let ssl = if k == DbKind::Sqlite { SslMode::Disable } else { SslMode::Prefer };
        (k, h, p, d, String::new(), ssl)
    } else {
        return None;
    };

    let final_user = if !user.trim().is_empty() {
        user.trim().to_string()
    } else {
        url_user
    };
    let final_name = if !name.trim().is_empty() {
        name.trim().to_string()
    } else if !database.is_empty() {
        database.clone()
    } else {
        format!("{}-{}", kind.label().to_ascii_lowercase(), host)
    };
    let env = infer_environment(&final_name, &host);

    Some(ConnectionConfig {
        id: id.to_string(),
        name: final_name,
        kind,
        host,
        port,
        database,
        username: final_user,
        environment: env,
        ssl_mode,
        ssl_ca_cert: String::new(),
    })
}

pub fn infer_environment(name: &str, host: &str) -> Environment {
    let hay = format!("{} {}", name.to_ascii_lowercase(), host.to_ascii_lowercase());
    if hay.contains("prod") {
        Environment::Production
    } else if hay.contains("stag") || hay.contains("uat") {
        Environment::Staging
    } else {
        Environment::Local
    }
}

fn extract_xml_attr(header: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let start = header.find(&needle)? + needle.len();
    let end = header[start..].find('"')?;
    Some(unescape_xml(&header[start..start + end]))
}

fn extract_xml_tag(body: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&close)?;
    Some(unescape_xml(&body[start..start + end]))
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_datagrip_xml_postgres_and_mysql() {
        let xml = r#"
        <project version="4">
          <component name="DataSourceManagerImpl">
            <data-source source="LOCAL" name="shop-prod" uuid="abc">
              <jdbc-url>jdbc:postgresql://prod.db.internal:5432/shop?sslmode=require</jdbc-url>
              <user-name>readonly</user-name>
            </data-source>
            <data-source source="LOCAL" name="billing-staging" uuid="def">
              <jdbc-url>jdbc:mysql://127.0.0.1:3307/billing</jdbc-url>
              <user-name>root</user-name>
            </data-source>
          </component>
        </project>
        "#;
        let items = parse_datagrip_xml(xml);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "shop-prod");
        assert_eq!(items[0].kind, DbKind::Postgres);
        assert_eq!(items[0].environment, Environment::Production);
        assert_eq!(items[0].ssl_mode, SslMode::Require);
        assert_eq!(items[0].username, "readonly");
        assert_eq!(items[1].kind, DbKind::Mysql);
        assert_eq!(items[1].port, 3307);
        assert_eq!(items[1].environment, Environment::Staging);
    }

    #[test]
    fn parses_dbeaver_json_connections() {
        let json = r#"{
            "connections": {
                "postgres-jdbc-1": {
                    "provider": "postgresql",
                    "name": "analytics-prod",
                    "configuration": {
                        "host": "db.prod.local",
                        "port": "5432",
                        "database": "analytics",
                        "url": "jdbc:postgresql://db.prod.local:5432/analytics",
                        "user": "bi_user"
                    }
                },
                "sqlite-jdbc-2": {
                    "provider": "sqlite",
                    "name": "local-cache",
                    "configuration": {
                        "database": "/tmp/cache.db",
                        "url": "jdbc:sqlite:/tmp/cache.db"
                    }
                }
            }
        }"#;
        let items = parse_dbeaver_json(json).expect("valid json");
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|c| c.name == "analytics-prod" && c.environment == Environment::Production));
        assert!(items.iter().any(|c| c.name == "local-cache" && c.kind == DbKind::Sqlite));
    }
}
