use crate::driver::{ColumnInfo, ConnectionConfig, Environment, TableInfo};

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
}

impl FilterOp {
    pub const ALL: [Self; 7] = [
        Self::Eq,
        Self::Neq,
        Self::Gt,
        Self::Lt,
        Self::Gte,
        Self::Lte,
        Self::Ilike,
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
        }
    }

    pub fn quotes_value(self) -> bool {
        matches!(self, Self::Eq | Self::Neq | Self::Ilike)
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

pub fn connections() -> Vec<ConnectionConfig> {
    vec![
        ConnectionConfig {
            id: "conn-local".into(),
            name: "toko_lokal".into(),
            kind: crate::driver::DbKind::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "toko_db".into(),
            username: "postgres".into(),
            environment: Environment::Local,
        },
        ConnectionConfig {
            id: "conn-prod".into(),
            name: "toko_server".into(),
            kind: crate::driver::DbKind::Postgres,
            host: "db.toko.internal".into(),
            port: 5432,
            database: "toko_prod".into(),
            username: "readonly_app".into(),
            environment: Environment::Production,
        },
    ]
}

pub fn tables() -> Vec<TableInfo> {
    vec![
        TableInfo { schema: "public".into(), name: "customers".into(), estimated_rows: 120, has_primary_key: true },
        TableInfo { schema: "public".into(), name: "orders".into(), estimated_rows: 860, has_primary_key: true },
        TableInfo { schema: "public".into(), name: "order_items".into(), estimated_rows: 2140, has_primary_key: true },
        TableInfo { schema: "public".into(), name: "products".into(), estimated_rows: 74, has_primary_key: true },
        TableInfo { schema: "public".into(), name: "categories".into(), estimated_rows: 9, has_primary_key: true },
        TableInfo { schema: "public".into(), name: "payments".into(), estimated_rows: 845, has_primary_key: true },
    ]
}

pub fn columns_for(table: &str) -> Vec<ColumnInfo> {
    match table {
        "orders" => vec![
            col("id", "integer", true, false),
            col("customer", "text", false, false),
            col("status", "order_status", false, false),
            col("total", "numeric", false, true),
            col("created_at", "timestamptz", false, false),
        ],
        "products" => vec![
            col("id", "integer", true, false),
            col("sku", "text", false, false),
            col("name", "text", false, false),
            col("price", "numeric", false, true),
            col("stock", "integer", false, true),
        ],
        "customers" => vec![
            col("id", "integer", true, false),
            col("name", "text", false, false),
            col("email", "text", false, false),
            col("city", "text", false, false),
            col("joined_at", "timestamptz", false, false),
        ],
        "order_items" => vec![
            col("id", "integer", true, false),
            col("order_id", "integer", false, true),
            col("product", "text", false, false),
            col("qty", "integer", false, true),
            col("subtotal", "numeric", false, true),
        ],
        "categories" => vec![
            col("id", "integer", true, false),
            col("slug", "text", false, false),
            col("name", "text", false, false),
        ],
        "payments" => vec![
            col("id", "integer", true, false),
            col("order_id", "integer", false, true),
            col("method", "text", false, false),
            col("amount", "numeric", false, true),
            col("paid_at", "timestamptz", false, false),
        ],
        _ => vec![],
    }
}

pub fn rows_for(table: &str) -> Vec<Vec<String>> {
    match table {
        "orders" => vec![
            r(&["1042", "Sari", "paid", "125000", "2026-12-21 10:40"]),
            r(&["1041", "Budi", "paid", "78000", "2026-12-20 10:39"]),
            r(&["1040", "Dewi", "paid", "175000", "2026-12-19 10:38"]),
            r(&["1039", "Agus", "paid", "56000", "2026-12-18 10:37"]),
            r(&["1038", "Rina", "paid", "240000", "2026-12-17 10:36"]),
            r(&["1037", "Joko", "paid", "99000", "2026-12-16 10:35"]),
            r(&["1036", "Maya", "paid", "62500", "2026-12-15 10:34"]),
            r(&["1035", "Andi", "paid", "310000", "2026-12-14 10:33"]),
            r(&["1034", "Putri", "paid", "87000", "2026-12-13 10:32"]),
            r(&["1033", "Bayu", "paid", "154000", "2026-12-12 10:31"]),
            r(&["1032", "Nadia", "paid", "215000", "2026-12-11 09:20"]),
            r(&["1031", "Hendra", "paid", "68000", "2026-12-10 14:11"]),
        ],
        "products" => vec![
            r(&["1", "KOPI-001", "Kopi Arabika Gayo 250g", "85000", "42"]),
            r(&["2", "KOPI-002", "Kopi Robusta Lampung 250g", "52000", "65"]),
            r(&["3", "TEH-001", "Teh Hijau Pucuk 100g", "48000", "29"]),
            r(&["4", "CML-004", "Keripik Pisang Coklat", "24000", "118"]),
            r(&["5", "ALAT-01", "Pour Over V60 Kaca", "145000", "16"]),
        ],
        "customers" => vec![
            r(&["1", "Sari", "sari@example.com", "Bandung", "2026-02-14 09:00"]),
            r(&["2", "Budi", "budi@example.com", "Jakarta", "2026-03-02 11:30"]),
            r(&["3", "Dewi", "dewi@example.com", "Yogyakarta", "2026-04-18 15:45"]),
            r(&["4", "Agus", "agus@example.com", "Surabaya", "2026-06-09 08:12"]),
            r(&["5", "Rina", "rina@example.com", "Semarang", "2026-08-22 17:04"]),
        ],
        "order_items" => vec![
            r(&["1", "1042", "Kopi Arabika Gayo 250g", "1", "85000"]),
            r(&["2", "1042", "Keripik Pisang Coklat", "1", "40000"]),
            r(&["3", "1041", "Kopi Robusta Lampung 250g", "1", "52000"]),
        ],
        "categories" => vec![
            r(&["1", "kopi", "Kopi"]),
            r(&["2", "teh", "Teh"]),
            r(&["3", "camilan", "Camilan"]),
            r(&["4", "alat-seduh", "Alat Seduh"]),
        ],
        "payments" => vec![
            r(&["501", "1042", "qris", "125000", "2026-12-21 10:42"]),
            r(&["500", "1041", "transfer", "78000", "2026-12-20 10:45"]),
            r(&["499", "1040", "qris", "175000", "2026-12-19 10:40"]),
        ],
        _ => vec![],
    }
}

pub fn initial_filters() -> Vec<FilterChip> {
    vec![
        FilterChip { id: 1, column: "status".into(), operator: FilterOp::Eq, value: "paid".into() },
        FilterChip { id: 2, column: "total".into(), operator: FilterOp::Gt, value: "50000".into() },
    ]
}

pub fn initial_pending_edits() -> Vec<PendingEdit> {
    vec![PendingEdit {
        table: "orders".into(),
        row_pk_value: "1040".into(),
        pk_column: "id".into(),
        column: "total".into(),
        old_value: "175000".into(),
        new_value: "185000".into(),
    }]
}

pub const DEFAULT_SQL: &str = "SELECT c.name, SUM(o.total) AS belanja\n\
FROM orders o\n\
JOIN customers c ON c.id = o.customer_id\n\
WHERE o.status = 'paid'\n\
GROUP BY c.name\n\
ORDER BY belanja DESC\n\
LIMIT 5;";

pub fn sql_result_columns() -> Vec<ColumnInfo> {
    vec![
        col("name", "text", false, false),
        col("belanja", "numeric", false, true),
    ]
}

pub fn sql_result_rows() -> Vec<Vec<String>> {
    vec![
        r(&["Andi", "1240000"]),
        r(&["Rina", "980000"]),
        r(&["Sari", "755000"]),
        r(&["Bayu", "612000"]),
        r(&["Dewi", "540000"]),
    ]
}

pub fn sql_history() -> Vec<QueryHistoryItem> {
    vec![
        QueryHistoryItem { sql: "SELECT * FROM orders LIMIT 100".into() },
        QueryHistoryItem { sql: "SELECT count(*) FROM products".into() },
        QueryHistoryItem { sql: "SELECT * FROM payments ORDER BY id DESC".into() },
    ]
}

fn col(name: &str, data_type: &str, is_primary_key: bool, is_numeric: bool) -> ColumnInfo {
    ColumnInfo {
        name: name.into(),
        data_type: data_type.into(),
        is_primary_key,
        is_numeric,
    }
}

fn r(vals: &[&str]) -> Vec<String> {
    vals.iter().map(|s| (*s).to_string()).collect()
}
