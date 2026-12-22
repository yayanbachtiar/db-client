use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::App;
use egui::{Context, KeyboardShortcut, Modifiers};
use tokio::runtime::Runtime;

use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, Environment, QueryResult,
    RowChange, SortDirection, TableFilter, TableInfo, TablePageRequest,
};
use crate::error::AppError;
use crate::keychain;
use crate::mock::{
    DEFAULT_SQL, FilterChip, FilterOp, PendingEdit, QueryHistoryItem, columns_for, connections,
    initial_filters, initial_pending_edits, rows_for, sql_history, sql_result_columns,
    sql_result_rows, tables,
};
use crate::mysql::MysqlDriver;
use crate::postgres::{ConnectionTestResult, PostgresDriver};
use crate::store;
use crate::theme::install_theme;
use crate::ui;

#[derive(Clone)]
pub enum ActiveDriver {
    Postgres(PostgresDriver),
    Mysql(MysqlDriver),
}

impl ActiveDriver {
    pub async fn test_connection(
        config: &ConnectionConfig,
        password: &str,
    ) -> Result<ConnectionTestResult, AppError> {
        match config.kind {
            DbKind::Postgres => PostgresDriver::test_connection(config, password).await,
            DbKind::Mysql => MysqlDriver::test_connection(config, password).await,
        }
    }

    pub async fn connect(config: &ConnectionConfig, password: &str) -> Result<Self, AppError> {
        match config.kind {
            DbKind::Postgres => PostgresDriver::connect(config, password)
                .await
                .map(Self::Postgres),
            DbKind::Mysql => MysqlDriver::connect(config, password)
                .await
                .map(Self::Mysql),
        }
    }

    pub async fn list_tables(&self) -> Result<Vec<TableInfo>, AppError> {
        match self {
            Self::Postgres(d) => d.list_tables().await,
            Self::Mysql(d) => d.list_tables().await,
        }
    }

    pub async fn fetch_table_page(&self, req: &TablePageRequest) -> Result<QueryResult, AppError> {
        match self {
            Self::Postgres(d) => d.fetch_table_page(req).await,
            Self::Mysql(d) => d.fetch_table_page(req).await,
        }
    }

    pub async fn query(&self, sql: &str) -> Result<QueryResult, AppError> {
        match self {
            Self::Postgres(d) => d.query(sql).await,
            Self::Mysql(d) => d.query(sql).await,
        }
    }

    pub async fn apply_changes(&self, changes: &[RowChange]) -> Result<ApplyChangesResult, AppError> {
        match self {
            Self::Postgres(d) => d.apply_changes(changes).await,
            Self::Mysql(d) => d.apply_changes(changes).await,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    DataGrid,
    SqlEditor,
    Connections,
}

#[derive(Clone, Debug)]
pub enum ConnFeedback {
    Info(String),
    Success(String),
    Error(String),
}

#[derive(Clone, Debug)]
pub struct SqlTab {
    pub id: u64,
    pub title: String,
    pub sql: String,
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<Vec<String>>,
    pub exec_ms: u64,
    pub running: bool,
    pub error: Option<String>,
    pub is_live: bool,
}

pub enum AsyncEvent {
    TestFinished(Result<ConnectionTestResult, AppError>),
    ConnectFinished {
        config: ConnectionConfig,
        result: Result<ActiveDriver, AppError>,
    },
    TablesLoaded(Result<Vec<TableInfo>, AppError>),
    PageLoaded(Result<QueryResult, AppError>),
    ChangesCommitted(Result<ApplyChangesResult, AppError>),
    SqlExecuted {
        tab_id: u64,
        result: Result<QueryResult, AppError>,
    },
}

pub struct ConnectionForm {
    pub kind: DbKind,
    pub name: String,
    pub host: String,
    pub port: String,
    pub database: String,
    pub username: String,
    pub password: String,
    pub environment: Environment,
}

impl Default for ConnectionForm {
    fn default() -> Self {
        Self {
            kind: DbKind::Postgres,
            name: String::new(),
            host: "localhost".into(),
            port: DbKind::Postgres.default_port().to_string(),
            database: String::new(),
            username: DbKind::Postgres.default_username().into(),
            password: String::new(),
            environment: Environment::Local,
        }
    }
}

impl ConnectionForm {
    pub fn to_config(&self, id: String) -> Result<ConnectionConfig, AppError> {
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .map_err(|_| AppError::Validation("Port harus berupa angka 1–65535".into()))?;
        let name = if self.name.trim().is_empty() {
            self.database.trim().to_string()
        } else {
            self.name.trim().to_string()
        };
        let config = ConnectionConfig {
            id,
            name: if name.is_empty() {
                "koneksi_baru".into()
            } else {
                name
            },
            kind: self.kind,
            host: self.host.trim().to_string(),
            port,
            database: self.database.trim().to_string(),
            username: self.username.trim().to_string(),
            environment: self.environment,
        };
        crate::postgres::validate_config(&config)?;
        Ok(config)
    }
}

pub struct DbClientApp {
    pub screen: Screen,
    pub connections: Vec<ConnectionConfig>,
    pub active_connection_id: String,
    pub active_driver: Option<ActiveDriver>,
    pub is_live_connection: bool,

    pub tables: Vec<TableInfo>,
    pub tables_loading: bool,
    pub tables_error: Option<String>,
    pub table_search: String,
    pub focus_table_search: bool,
    pub open_tabs: Vec<String>,
    pub active_schema: String,
    pub active_table: String,
    pub page_loading: bool,
    pub page_error: Option<String>,
    pub page_exec_ms: u64,
    pub live_columns: Vec<ColumnInfo>,
    pub live_rows: Vec<Vec<String>>,
    pub pending_page_reload: bool,
    pub filters_by_table: HashMap<String, Vec<FilterChip>>,
    pub next_filter_id: u64,
    pub adding_filter: bool,
    pub new_filter_col: String,
    pub new_filter_op: FilterOp,
    pub new_filter_val: String,
    pub sort_column: Option<String>,
    pub sort_desc: bool,
    pub page: usize,
    pub rows_by_table: HashMap<String, Vec<Vec<String>>>,
    pub pending_edits: Vec<PendingEdit>,
    pub editing_cell: Option<(String, String, String)>,
    pub status_message: Option<String>,

    // SQL Editor multi-tab state
    pub sql_tabs: Vec<SqlTab>,
    pub active_sql_tab_id: u64,
    pub next_sql_tab_id: u64,
    pub sql_history: Vec<QueryHistoryItem>,

    // Connections screen state
    pub conn_form: ConnectionForm,
    pub conn_feedback: Option<ConnFeedback>,
    pub conn_busy: bool,

    // Async runtime bridge
    runtime: Runtime,
    event_tx: Sender<AsyncEvent>,
    event_rx: Receiver<AsyncEvent>,
}

impl DbClientApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_theme(&cc.egui_ctx);

        let runtime = Runtime::new().expect("failed to initialize tokio runtime");
        let (event_tx, event_rx) = mpsc::channel();

        let saved = store::load_connections().unwrap_or_default();
        let conns = if saved.is_empty() {
            connections()
        } else {
            saved
        };
        let active_connection_id = conns[0].id.clone();

        let tbls = tables();
        let mut rows_by_table = HashMap::new();
        for t in &tbls {
            rows_by_table.insert(t.name.clone(), rows_for(&t.name));
        }
        let mut filters_by_table = HashMap::new();
        filters_by_table.insert("orders".into(), initial_filters());

        Self {
            screen: Screen::DataGrid,
            connections: conns,
            active_connection_id,
            active_driver: None,
            is_live_connection: false,
            tables: tbls,
            tables_loading: false,
            tables_error: None,
            table_search: String::new(),
            focus_table_search: false,
            open_tabs: vec!["orders".into(), "products".into(), "customers".into()],
            active_schema: "public".into(),
            active_table: "orders".into(),
            page_loading: false,
            page_error: None,
            page_exec_ms: 0,
            live_columns: Vec::new(),
            live_rows: Vec::new(),
            pending_page_reload: false,
            filters_by_table,
            next_filter_id: 3,
            adding_filter: false,
            new_filter_col: String::new(),
            new_filter_op: FilterOp::Eq,
            new_filter_val: String::new(),
            sort_column: Some("id".into()),
            sort_desc: true,
            page: 1,
            rows_by_table,
            pending_edits: initial_pending_edits(),
            editing_cell: None,
            status_message: None,
            sql_tabs: vec![SqlTab {
                id: 1,
                title: "Query 1".into(),
                sql: DEFAULT_SQL.into(),
                columns: sql_result_columns(),
                rows: sql_result_rows(),
                exec_ms: 14,
                running: false,
                error: None,
                is_live: false,
            }],
            active_sql_tab_id: 1,
            next_sql_tab_id: 2,
            sql_history: {
                let persisted = store::load_history().unwrap_or_default();
                if persisted.is_empty() {
                    sql_history()
                } else {
                    persisted
                        .into_iter()
                        .map(|sql| QueryHistoryItem { sql })
                        .collect()
                }
            },
            conn_form: ConnectionForm::default(),
            conn_feedback: None,
            conn_busy: false,
            runtime,
            event_tx,
            event_rx,
        }
    }

    pub fn active_connection(&self) -> &ConnectionConfig {
        self.connections
            .iter()
            .find(|c| c.id == self.active_connection_id)
            .unwrap_or(&self.connections[0])
    }

    pub fn start_test_connection(&mut self, ctx: Context) {
        let config = match self.conn_form.to_config("test".into()) {
            Ok(cfg) => cfg,
            Err(err) => {
                self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
                return;
            }
        };
        let password = self.conn_form.password.clone();
        self.conn_busy = true;
        self.conn_feedback = Some(ConnFeedback::Info("Menguji koneksi PostgreSQL...".into()));

        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = ActiveDriver::test_connection(&config, &password).await;
            let _ = tx.send(AsyncEvent::TestFinished(res));
            ctx.request_repaint();
        });
    }

    pub fn start_save_and_connect(&mut self, ctx: Context) {
        let id = uuid::Uuid::new_v4().to_string();
        let config = match self.conn_form.to_config(id) {
            Ok(cfg) => cfg,
            Err(err) => {
                self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
                return;
            }
        };
        let password = std::mem::take(&mut self.conn_form.password);

        // Persist password in OS keychain (never in metadata JSON).
        if !password.is_empty()
            && let Err(err) = keychain::save_password(&config.id, &password)
        {
            self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
            return;
        }

        // Persist connection metadata in app data dir.
        let mut next_conns = self.connections.clone();
        next_conns.push(config.clone());
        if let Err(err) = store::save_connections(&next_conns) {
            self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
            return;
        }
        self.connections = next_conns;

        self.start_connect_with_password(config, password, ctx);
    }

    pub fn start_connect_saved(&mut self, config: ConnectionConfig, ctx: Context) {
        let password = match keychain::get_password(&config.id) {
            Ok(Some(pw)) => pw,
            Ok(None) => String::new(),
            Err(err) => {
                self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
                return;
            }
        };
        self.start_connect_with_password(config, password, ctx);
    }

    fn start_connect_with_password(&mut self, config: ConnectionConfig, password: String, ctx: Context) {
        self.conn_busy = true;
        self.conn_feedback = Some(ConnFeedback::Info(format!(
            "Menghubungkan ke {} ({} · {}:{})...",
            config.name,
            config.kind.label(),
            config.host,
            config.port
        )));

        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = ActiveDriver::connect(&config, &password).await;
            let _ = tx.send(AsyncEvent::ConnectFinished {
                config,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    fn start_load_tables(&mut self, driver: ActiveDriver, ctx: Context) {
        self.tables_loading = true;
        self.tables_error = None;
        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = driver.list_tables().await;
            let _ = tx.send(AsyncEvent::TablesLoaded(res));
            ctx.request_repaint();
        });
    }

    pub fn start_load_page(&mut self, ctx: Context) {
        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        if self.active_table.is_empty() {
            return;
        }
        let filters = self
            .current_filters()
            .into_iter()
            .map(|f| TableFilter {
                column: f.column,
                operator: f.operator.symbol().to_string(),
                value: f.value,
            })
            .collect();
        let req = TablePageRequest {
            schema: self.active_schema.clone(),
            table: self.active_table.clone(),
            filters,
            sort_column: self.sort_column.clone(),
            sort_direction: if self.sort_desc {
                SortDirection::Desc
            } else {
                SortDirection::Asc
            },
            limit: 50,
            offset: ((self.page.saturating_sub(1)) * 50) as i64,
        };
        self.page_loading = true;
        self.page_error = None;
        self.pending_page_reload = false;
        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = driver.fetch_table_page(&req).await;
            let _ = tx.send(AsyncEvent::PageLoaded(res));
            ctx.request_repaint();
        });
    }

    fn poll_async_events(&mut self, ctx: &Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                AsyncEvent::TestFinished(Ok(info)) => {
                    self.conn_busy = false;
                    self.conn_feedback = Some(ConnFeedback::Success(format!(
                        "Terhubung ke PostgreSQL {} ({} ms)",
                        info.server_version, info.latency_ms
                    )));
                }
                AsyncEvent::TestFinished(Err(err)) => {
                    self.conn_busy = false;
                    self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
                }
                AsyncEvent::ConnectFinished {
                    config,
                    result: Ok(driver),
                } => {
                    self.conn_busy = false;
                    self.active_connection_id = config.id;
                    let driver_clone = driver.clone();
                    self.active_driver = Some(driver);
                    self.is_live_connection = true;
                    self.conn_feedback = None;
                    self.status_message = Some(format!(
                        "Terhubung ke {} ({})",
                        config.name,
                        config.environment.label()
                    ));
                    self.screen = Screen::DataGrid;
                    self.start_load_tables(driver_clone, ctx.clone());
                }
                AsyncEvent::ConnectFinished {
                    config: _,
                    result: Err(err),
                } => {
                    self.conn_busy = false;
                    self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
                }
                AsyncEvent::TablesLoaded(Ok(tbls)) => {
                    self.tables_loading = false;
                    self.tables_error = None;
                    self.tables = tbls;
                    self.pending_edits.clear();
                    self.editing_cell = None;
                    self.open_tabs.clear();
                    if let Some(first) = self.tables.first().cloned() {
                        self.active_schema = first.schema.clone();
                        self.select_table(&first.name);
                        self.pending_page_reload = true;
                    } else {
                        self.active_table.clear();
                        self.live_columns.clear();
                        self.live_rows.clear();
                    }
                }
                AsyncEvent::TablesLoaded(Err(err)) => {
                    self.tables_loading = false;
                    self.tables_error = Some(err.to_string());
                }
                AsyncEvent::PageLoaded(Ok(result)) => {
                    self.page_loading = false;
                    self.page_error = None;
                    self.page_exec_ms = result.execution_ms;
                    self.live_columns = result.columns;
                    self.live_rows = result
                        .rows
                        .into_iter()
                        .map(|row| row.into_iter().map(json_value_to_display).collect())
                        .collect();
                }
                AsyncEvent::PageLoaded(Err(err)) => {
                    self.page_loading = false;
                    self.page_error = Some(err.to_string());
                }
                AsyncEvent::ChangesCommitted(Ok(res)) => {
                    self.pending_edits.retain(|e| e.table != self.active_table);
                    self.editing_cell = None;
                    self.page_error = None;
                    self.status_message = Some(format!(
                        "{} baris diperbarui dalam 1 transaksi",
                        res.affected_rows
                    ));
                    self.pending_page_reload = true;
                }
                AsyncEvent::ChangesCommitted(Err(err)) => {
                    // Keep staged edits intact so the user can review or discard after rollback.
                    self.page_error = Some(err.to_string());
                }
                AsyncEvent::SqlExecuted { tab_id, result } => {
                    if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.running = false;
                        match result {
                            Ok(res) => {
                                tab.error = None;
                                tab.is_live = true;
                                tab.exec_ms = res.execution_ms;
                                tab.columns = res.columns;
                                tab.rows = res
                                    .rows
                                    .into_iter()
                                    .map(|r| r.into_iter().map(json_value_to_display).collect())
                                    .collect();
                            }
                            Err(err) => {
                                tab.error = Some(err.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn can_edit_active_table(&self) -> bool {
        if self.active_connection().environment.is_read_only() {
            return false;
        }
        self.tables
            .iter()
            .find(|t| t.name == self.active_table)
            .is_some_and(|t| t.has_primary_key)
    }

    pub fn active_columns(&self) -> Vec<ColumnInfo> {
        if self.is_live_connection && !self.live_columns.is_empty() {
            self.live_columns.clone()
        } else {
            columns_for(&self.active_table)
        }
    }

    pub fn select_table(&mut self, table: &str) {
        if let Some(info) = self.tables.iter().find(|t| t.name == table) {
            self.active_schema = info.schema.clone();
        }
        self.active_table = table.to_string();
        self.page = 1;
        self.editing_cell = None;
        self.adding_filter = false;
        self.sort_column = if self.is_live_connection {
            None
        } else {
            columns_for(table).first().map(|c| c.name.clone())
        };
        self.sort_desc = !self.is_live_connection && table == "orders";
        if !self.open_tabs.iter().any(|t| t == table) {
            self.open_tabs.push(table.to_string());
        }
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
    }

    pub fn current_filters(&self) -> Vec<FilterChip> {
        self.filters_by_table
            .get(&self.active_table)
            .cloned()
            .unwrap_or_default()
    }

    pub fn add_filter(&mut self, chip: FilterChip) {
        self.filters_by_table
            .entry(self.active_table.clone())
            .or_default()
            .push(chip);
        self.page = 1;
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
    }

    pub fn remove_filter(&mut self, id: u64) {
        if let Some(list) = self.filters_by_table.get_mut(&self.active_table) {
            list.retain(|f| f.id != id);
        }
        self.page = 1;
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
    }

    pub fn toggle_sort(&mut self, column: &str) {
        if self.sort_column.as_deref() == Some(column) {
            self.sort_desc = !self.sort_desc;
        } else {
            self.sort_column = Some(column.to_string());
            self.sort_desc = false;
        }
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
    }

    pub fn current_table_edits(&self) -> Vec<PendingEdit> {
        self.pending_edits
            .iter()
            .filter(|e| e.table == self.active_table)
            .cloned()
            .collect()
    }

    pub fn has_pending_edit(&self, row_pk: &str, col: &str) -> bool {
        self.pending_edits
            .iter()
            .any(|e| e.table == self.active_table && e.row_pk_value == row_pk && e.column == col)
    }

    pub fn stage_edit(&mut self, row_pk: &str, col: &str, new_val: &str) {
        if !self.can_edit_active_table() {
            return;
        }
        let cols = self.active_columns();
        let Some(pk_idx) = cols.iter().position(|c| c.is_primary_key) else {
            return;
        };
        let Some(col_idx) = cols.iter().position(|c| c.name == col) else {
            return;
        };
        let pk_col_name = cols[pk_idx].name.clone();
        let source_rows = if self.is_live_connection {
            Some(&self.live_rows)
        } else {
            self.rows_by_table.get(&self.active_table)
        };
        let old_val = source_rows
            .and_then(|rows| {
                rows.iter()
                    .find(|r| r.get(pk_idx).map(String::as_str) == Some(row_pk))
            })
            .and_then(|r| r.get(col_idx).cloned())
            .unwrap_or_default();

        self.pending_edits
            .retain(|e| !(e.table == self.active_table && e.row_pk_value == row_pk && e.column == col));

        if new_val != old_val {
            self.pending_edits.push(PendingEdit {
                table: self.active_table.clone(),
                row_pk_value: row_pk.to_string(),
                pk_column: pk_col_name,
                column: col.to_string(),
                old_value: old_val,
                new_value: new_val.to_string(),
            });
        }
    }

    pub fn discard_pending_edits(&mut self) {
        self.pending_edits.retain(|e| e.table != self.active_table);
        self.editing_cell = None;
    }

    pub fn commit_pending_edits(&mut self, ctx: &Context) {
        if !self.can_edit_active_table() {
            self.page_error = Some(AppError::ReadOnlyConnection.to_string());
            return;
        }
        let edits = self.current_table_edits();
        if edits.is_empty() {
            return;
        }

        if let Some(driver) = self.active_driver.clone()
            && self.is_live_connection
        {
            let cols = self.active_columns();
            let changes = group_edits_to_row_changes(
                &self.active_schema,
                &self.active_table,
                &cols,
                &edits,
            );
            let tx = self.event_tx.clone();
            let ctx = ctx.clone();
            self.runtime.spawn(async move {
                let res = driver.apply_changes(&changes).await;
                let _ = tx.send(AsyncEvent::ChangesCommitted(res));
                ctx.request_repaint();
            });
            return;
        }

        let cols = columns_for(&self.active_table);
        let Some(pk_idx) = cols.iter().position(|c| c.is_primary_key) else {
            return;
        };
        if let Some(rows) = self.rows_by_table.get_mut(&self.active_table) {
            for edit in &edits {
                if let Some(col_idx) = cols.iter().position(|c| c.name == edit.column)
                    && let Some(row) = rows
                        .iter_mut()
                        .find(|r| r.get(pk_idx).map(String::as_str) == Some(&edit.row_pk_value))
                    && col_idx < row.len()
                {
                    row[col_idx] = edit.new_value.clone();
                }
            }
        }
        let count = edits.len();
        self.pending_edits.retain(|e| e.table != self.active_table);
        self.status_message = Some(format!("{count} perubahan disimpan (simulasi dummy)"));
    }

    pub fn filtered_and_patched_rows(&self) -> Vec<(String, Vec<String>)> {
        let cols = columns_for(&self.active_table);
        let Some(rows) = self.rows_by_table.get(&self.active_table) else {
            return Vec::new();
        };
        let pk_idx = cols.iter().position(|c| c.is_primary_key).unwrap_or(0);
        let filters = self.current_filters();

        let mut out: Vec<(String, Vec<String>)> = rows
            .iter()
            .filter_map(|row| {
                let row_pk = row.get(pk_idx).cloned().unwrap_or_default();
                let mut patched = row.clone();
                for edit in &self.pending_edits {
                    if edit.table == self.active_table
                        && edit.row_pk_value == row_pk
                        && let Some(col_idx) = cols.iter().position(|c| c.name == edit.column)
                        && col_idx < patched.len()
                    {
                        patched[col_idx] = edit.new_value.clone();
                    }
                }
                let ok = filters.iter().all(|f| matches_filter(&cols, &patched, f));
                ok.then_some((row_pk, patched))
            })
            .collect();

        if let Some(sort_col) = &self.sort_column
            && let Some(sort_idx) = cols.iter().position(|c| c.name == *sort_col)
        {
            out.sort_by(|a, b| {
                let av = a.1.get(sort_idx).map(String::as_str).unwrap_or("");
                let bv = b.1.get(sort_idx).map(String::as_str).unwrap_or("");
                let ord = match (av.parse::<f64>(), bv.parse::<f64>()) {
                    (Ok(an), Ok(bn)) => an.partial_cmp(&bn).unwrap_or(std::cmp::Ordering::Equal),
                    _ => av.cmp(bv),
                };
                if self.sort_desc { ord.reverse() } else { ord }
            });
        }

        out
    }

    pub fn active_sql_tab(&self) -> &SqlTab {
        self.sql_tabs
            .iter()
            .find(|t| t.id == self.active_sql_tab_id)
            .unwrap_or(&self.sql_tabs[0])
    }

    pub fn active_sql_tab_mut(&mut self) -> &mut SqlTab {
        let id = self.active_sql_tab_id;
        if let Some(idx) = self.sql_tabs.iter().position(|t| t.id == id) {
            &mut self.sql_tabs[idx]
        } else {
            &mut self.sql_tabs[0]
        }
    }

    pub fn new_sql_tab(&mut self) {
        let id = self.next_sql_tab_id;
        self.next_sql_tab_id += 1;
        self.sql_tabs.push(SqlTab {
            id,
            title: format!("Query {id}"),
            sql: String::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            exec_ms: 0,
            running: false,
            error: None,
            is_live: self.is_live_connection,
        });
        self.active_sql_tab_id = id;
    }

    pub fn close_sql_tab(&mut self, id: u64) {
        if self.sql_tabs.len() <= 1 {
            return;
        }
        if let Some(pos) = self.sql_tabs.iter().position(|t| t.id == id) {
            self.sql_tabs.remove(pos);
            if self.active_sql_tab_id == id {
                let next_idx = pos.min(self.sql_tabs.len() - 1);
                self.active_sql_tab_id = self.sql_tabs[next_idx].id;
            }
        }
    }

    pub fn run_sql_editor(&mut self, ctx: &Context) {
        let (tab_id, sql_raw) = {
            let tab = self.active_sql_tab();
            (tab.id, tab.sql.clone())
        };
        let compact = sql_raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if compact.is_empty() {
            return;
        }

        // Update and persist query history (deduplicated, newest first, max 25).
        self.sql_history.retain(|h| h.sql != compact);
        self.sql_history.insert(0, QueryHistoryItem { sql: compact });
        self.sql_history.truncate(25);
        let serialized: Vec<String> = self.sql_history.iter().map(|h| h.sql.clone()).collect();
        let _ = store::save_history(&serialized);

        if let Some(driver) = self.active_driver.clone()
            && self.is_live_connection
        {
            if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.running = true;
                tab.error = None;
            }
            let tx = self.event_tx.clone();
            let ctx = ctx.clone();
            self.runtime.spawn(async move {
                let result = driver.query(&sql_raw).await;
                let _ = tx.send(AsyncEvent::SqlExecuted { tab_id, result });
                ctx.request_repaint();
            });
            return;
        }

        if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.error = None;
            tab.exec_ms = 12;
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::E))
        }) {
            self.screen = Screen::SqlEditor;
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::N))
        }) {
            self.screen = Screen::Connections;
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::P))
        }) {
            self.screen = Screen::DataGrid;
            self.focus_table_search = true;
        }
    }
}

fn matches_filter(cols: &[ColumnInfo], row: &[String], filter: &FilterChip) -> bool {
    let Some(idx) = cols.iter().position(|c| c.name == filter.column) else {
        return true;
    };
    let Some(raw) = row.get(idx) else {
        return false;
    };
    let target = filter.value.trim();
    let num_cmp = match (raw.parse::<f64>(), target.parse::<f64>()) {
        (Ok(rn), Ok(tn)) => Some((rn, tn)),
        _ => None,
    };

    match filter.operator {
        FilterOp::Eq => raw.eq_ignore_ascii_case(target),
        FilterOp::Neq => !raw.eq_ignore_ascii_case(target),
        FilterOp::Gt => num_cmp.map_or_else(|| raw.as_str() > target, |(a, b)| a > b),
        FilterOp::Lt => num_cmp.map_or_else(|| raw.as_str() < target, |(a, b)| a < b),
        FilterOp::Gte => num_cmp.map_or_else(|| raw.as_str() >= target, |(a, b)| a >= b),
        FilterOp::Lte => num_cmp.map_or_else(|| raw.as_str() <= target, |(a, b)| a <= b),
        FilterOp::Ilike => raw.to_lowercase().contains(&target.to_lowercase()),
    }
}

fn parse_edit_value(raw: &str, is_numeric: bool) -> serde_json::Value {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("NULL") {
        return serde_json::Value::Null;
    }
    if is_numeric
        && let Ok(n) = trimmed.parse::<i64>()
    {
        return serde_json::Value::Number(n.into());
    }
    if is_numeric
        && let Ok(f) = trimmed.parse::<f64>()
        && let Some(num) = serde_json::Number::from_f64(f)
    {
        return serde_json::Value::Number(num);
    }
    serde_json::Value::String(raw.to_string())
}

struct RowEditGroup {
    pk_col: String,
    pk_val: String,
    updates: Vec<(String, serde_json::Value)>,
}

/// Groups multiple staged column edits on the same row into one atomic `RowChange::Update`.
pub fn group_edits_to_row_changes(
    schema: &str,
    table: &str,
    columns: &[ColumnInfo],
    edits: &[PendingEdit],
) -> Vec<RowChange> {
    let mut grouped: Vec<RowEditGroup> = Vec::new();
    for edit in edits {
        let is_numeric = columns
            .iter()
            .find(|c| c.name == edit.column)
            .is_some_and(|c| c.is_numeric);
        let val = parse_edit_value(&edit.new_value, is_numeric);
        if let Some(group) = grouped
            .iter_mut()
            .find(|g| g.pk_col == edit.pk_column && g.pk_val == edit.row_pk_value)
        {
            group.updates.push((edit.column.clone(), val));
        } else {
            grouped.push(RowEditGroup {
                pk_col: edit.pk_column.clone(),
                pk_val: edit.row_pk_value.clone(),
                updates: vec![(edit.column.clone(), val)],
            });
        }
    }

    grouped
        .into_iter()
        .map(|g| {
            let pk_is_num = columns
                .iter()
                .find(|c| c.name == g.pk_col)
                .is_some_and(|c| c.is_numeric);
            let parsed_pk =
                parse_edit_value(&g.pk_val, pk_is_num || g.pk_val.parse::<i64>().is_ok());
            RowChange::Update {
                schema: schema.to_string(),
                table: table.to_string(),
                primary_key: vec![(g.pk_col, parsed_pk)],
                updates: g.updates,
            }
        })
        .collect()
}

fn json_value_to_display(value: serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "NULL".to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    }
}

/// Groups tables by schema preserving sorted schema and table order, filtering on `schema.name`.
pub fn group_tables_by_schema(tables: &[TableInfo], query: &str) -> Vec<(String, Vec<TableInfo>)> {
    let q = query.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<TableInfo>)> = Vec::new();
    for tbl in tables {
        let full = format!("{}.{}", tbl.schema, tbl.name).to_lowercase();
        if !q.is_empty() && !full.contains(&q) {
            continue;
        }
        if let Some((_, list)) = groups.iter_mut().find(|(s, _)| s == &tbl.schema) {
            list.push(tbl.clone());
        } else {
            groups.push((tbl.schema.clone(), vec![tbl.clone()]));
        }
    }
    groups
}

impl App for DbClientApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_async_events(&ctx);
        if self.pending_page_reload && self.is_live_connection {
            self.start_load_page(ctx.clone());
        }
        self.handle_global_shortcuts(&ctx);

        match self.screen {
            Screen::DataGrid => ui::data_grid::show(self, ui),
            Screen::SqlEditor => ui::sql_editor::show(self, ui),
            Screen::Connections => ui::connections::show(self, ui),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_edit_preview_quotes_strings_and_leaves_numbers() {
        let numeric_edit = PendingEdit {
            table: "orders".into(),
            row_pk_value: "1040".into(),
            pk_column: "id".into(),
            column: "total".into(),
            old_value: "175000".into(),
            new_value: "185000".into(),
        };
        assert_eq!(
            numeric_edit.preview_sql(),
            "UPDATE orders SET total = 185000 WHERE id = 1040;"
        );

        let text_edit = PendingEdit {
            table: "orders".into(),
            row_pk_value: "1040".into(),
            pk_column: "id".into(),
            column: "customer".into(),
            old_value: "Dewi".into(),
            new_value: "D'Ayu".into(),
        };
        assert_eq!(
            text_edit.preview_sql(),
            "UPDATE orders SET customer = 'D''Ayu' WHERE id = 1040;"
        );
    }

    #[test]
    fn filter_handles_numeric_and_text_comparisons() {
        let cols = columns_for("orders");
        let row = vec![
            "1040".into(),
            "Dewi".into(),
            "paid".into(),
            "185000".into(),
            "2026-12-19 10:38".into(),
        ];
        assert!(matches_filter(
            &cols,
            &row,
            &FilterChip {
                id: 1,
                column: "status".into(),
                operator: FilterOp::Eq,
                value: "paid".into()
            }
        ));
        assert!(matches_filter(
            &cols,
            &row,
            &FilterChip {
                id: 2,
                column: "total".into(),
                operator: FilterOp::Gt,
                value: "50000".into()
            }
        ));
        assert!(!matches_filter(
            &cols,
            &row,
            &FilterChip {
                id: 3,
                column: "total".into(),
                operator: FilterOp::Lt,
                value: "50000".into()
            }
        ));
    }

    #[test]
    fn group_tables_by_schema_filters_and_preserves_order() {
        let input = vec![
            TableInfo { schema: "analytics".into(), name: "events".into(), estimated_rows: 100, has_primary_key: false },
            TableInfo { schema: "public".into(), name: "customers".into(), estimated_rows: 12, has_primary_key: true },
            TableInfo { schema: "public".into(), name: "orders".into(), estimated_rows: 40, has_primary_key: true },
        ];
        let all = group_tables_by_schema(&input, "");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].0, "analytics");
        assert_eq!(all[1].0, "public");
        assert_eq!(all[1].1.len(), 2);

        let filtered = group_tables_by_schema(&input, "public.ord");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].1[0].name, "orders");
    }
}
