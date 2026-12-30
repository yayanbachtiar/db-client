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
