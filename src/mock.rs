//! Shared filter, staged edit, and query history data models.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterChip {
    pub id: u64,
    pub column: String,
    pub operator: FilterOp,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOp {
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    Ilike,
    In,
    IsNull,
    IsNotNull,
}

impl FilterOp {
    pub const ALL: [Self; 10] = [
        Self::Eq,
        Self::Neq,
        Self::Gt,
        Self::Lt,
        Self::Gte,
        Self::Lte,
        Self::Ilike,
        Self::In,
        Self::IsNull,
        Self::IsNotNull,
    ];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Eq => "=",
            Self::Neq => "!=",
            Self::Gt => ">",
            Self::Lt => "<",
            Self::Gte => ">=",
            Self::Lte => "<=",
            Self::Ilike => "ILIKE",
            Self::In => "IN",
            Self::IsNull => "IS NULL",
            Self::IsNotNull => "IS NOT NULL",
        }
    }

    pub fn quotes_value(self) -> bool {
        matches!(self, Self::Eq | Self::Neq | Self::Ilike)
    }

    pub fn requires_value(self) -> bool {
        !matches!(self, Self::IsNull | Self::IsNotNull)
    }
}

#[derive(Clone, Debug)]
pub struct PendingEdit {
    pub table: String,
    pub row_pk_value: String,
    pub pk_column: String,
    pub column: String,
    pub old_value: String,
    pub new_value: String,
}

impl PendingEdit {
    pub fn preview_sql(&self) -> String {
        let formatted_val = if self.new_value.eq_ignore_ascii_case("NULL") {
            "NULL".to_string()
        } else if self.new_value.parse::<f64>().is_ok() {
            self.new_value.clone()
        } else {
            format!("'{}'", self.new_value.replace('\'', "''"))
        };
        let formatted_pk = if self.row_pk_value.parse::<f64>().is_ok() {
            self.row_pk_value.clone()
        } else {
            format!("'{}'", self.row_pk_value.replace('\'', "''"))
        };
        format!(
            "UPDATE {} SET {} = {} WHERE {} = {};",
            self.table, self.column, formatted_val, self.pk_column, formatted_pk
        )
    }
}

#[derive(Clone, Debug)]
pub struct QueryHistoryItem {
    pub sql: String,
}

// ---------------------------------------------------------------------------
// Demo dataset used when Latch is launched with `--demo`
// ---------------------------------------------------------------------------

use crate::driver::{ColumnInfo, ConnectionConfig, DbKind, Environment, SslMode, TableInfo};

pub fn demo_connections() -> Vec<ConnectionConfig> {
    vec![
        ConnectionConfig {
            id: "demo-shop-prod".into(),
            name: "shop-prod".into(),
            kind: DbKind::Postgres,
            host: "prod-pg.internal".into(),
            port: 5432,
            database: "shop".into(),
            username: "readonly".into(),
            environment: Environment::Production,
            ssl_mode: SslMode::Require,
            ssl_ca_cert: String::new(),
        },
        ConnectionConfig {
            id: "demo-billing-staging".into(),
            name: "billing-staging".into(),
            kind: DbKind::Mysql,
            host: "staging-mysql.internal".into(),
            port: 3306,
            database: "billing".into(),
            username: "app_stage".into(),
            environment: Environment::Staging,
            ssl_mode: SslMode::Prefer,
            ssl_ca_cert: String::new(),
        },
        ConnectionConfig {
            id: "demo-analytics-local".into(),
            name: "analytics-dev".into(),
            kind: DbKind::Sqlite,
            host: String::new(),
            port: 0,
            database: "demo_analytics.db".into(),
            username: String::new(),
            environment: Environment::Local,
            ssl_mode: SslMode::Disable,
            ssl_ca_cert: String::new(),
        },
    ]
}

pub fn demo_tables() -> Vec<TableInfo> {
    vec![
        TableInfo {
            schema: "public".into(),
            name: "orders".into(),
            estimated_rows: 1_842_310,
            has_primary_key: true,
        },
        TableInfo {
            schema: "public".into(),
            name: "customers".into(),
            estimated_rows: 64_200,
            has_primary_key: true,
        },
        TableInfo {
            schema: "public".into(),
            name: "products".into(),
            estimated_rows: 2_418,
            has_primary_key: true,
        },
    ]
}

pub fn demo_table_data(table: &str) -> (Vec<ColumnInfo>, Vec<Vec<String>>) {
    match table {
        "customers" => (
            vec![
                col("id", "uuid", true, false),
                col("email", "text", false, false),
                col("name", "text", false, false),
                col("tier", "text", false, false),
                col("created_at", "timestamptz", false, false),
            ],
            vec![
                row(&["c-01", "nadia@acme.id", "Nadia Pratama", "enterprise", "2026-10-02 09:14:00Z"]),
                row(&["c-02", "budi@studio.co", "Budi Santoso", "pro", "2026-11-11 14:22:18Z"]),
                row(&["c-03", "sari@karya.dev", "Sari Wijaya", "starter", "2026-12-01 07:05:44Z"]),
                row(&["c-04", "reza@nusantara.io", "Reza Mahendra", "pro", "2026-12-19 18:40:09Z"]),
            ],
        ),
        "products" => (
            vec![
                col("sku", "text", true, false),
                col("name", "text", false, false),
                col("price_cents", "bigint", false, true),
                col("stock", "integer", false, true),
                col("active", "boolean", false, false),
            ],
            vec![
                row(&["SKU-101", "Mechanical Keyboard", "14900", "42", "true"]),
                row(&["SKU-204", "USB-C Dock Pro", "8900", "19", "true"]),
                row(&["SKU-309", "4K Monitor 27\"", "42900", "7", "true"]),
                row(&["SKU-412", "Desk Lamp LED", "3900", "0", "false"]),
            ],
        ),
        _ => (
            vec![
                col("id", "bigint", true, true),
                col("customer_email", "text", false, false),
                col("status", "text", false, false),
                col("total_usd", "numeric", false, true),
                col("created_at", "timestamptz", false, false),
            ],
            vec![
                row(&["10482", "nadia@acme.id", "paid", "429.00", "2026-12-30 14:22:10Z"]),
                row(&["10481", "budi@studio.co", "paid", "149.00", "2026-12-30 13:58:02Z"]),
                row(&["10480", "sari@karya.dev", "pending", "89.00", "2026-12-30 13:41:55Z"]),
                row(&["10479", "reza@nusantara.io", "refunded", "39.00", "2026-12-30 12:19:40Z"]),
                row(&["10478", "nadia@acme.id", "paid", "298.00", "2026-12-30 11:05:12Z"]),
                row(&["10477", "dina@craft.id", "failed", "189.00", "2026-12-30 10:44:31Z"]),
            ],
        ),
    }
}

pub fn demo_sql_default() -> &'static str {
    "SELECT id, customer_email, status, total_usd, created_at\nFROM \"public\".\"orders\"\nWHERE status = 'paid'\nORDER BY created_at DESC\nLIMIT 500;"
}

fn col(name: &str, data_type: &str, is_primary_key: bool, is_numeric: bool) -> ColumnInfo {
    ColumnInfo {
        name: name.into(),
        data_type: data_type.into(),
        is_primary_key,
        is_numeric,
        is_nullable: !is_primary_key,
        pk_position: if is_primary_key { Some(1) } else { None },
        ..Default::default()
    }
}

fn row(vals: &[&str]) -> Vec<String> {
    vals.iter().map(|s| (*s).to_string()).collect()
}
