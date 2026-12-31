use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use eframe::App;
use egui::{Context, KeyboardShortcut, Modifiers};
use tokio::runtime::Runtime;

use crate::driver::{
    ApplyChangesResult, ColumnInfo, ConnectionConfig, DbDriver, DbKind, Environment, ProcessInfo,
    QueryResult, RowChange, SortDirection, TableFilter, TableInfo, TablePageRequest,
    TableStructure,
};
use crate::error::AppError;
use crate::i18n;
use crate::keychain;
use crate::mock::{FilterChip, FilterOp, PendingEdit, QueryHistoryItem};
use crate::mysql::MysqlDriver;
use crate::postgres::{ConnectionTestResult, PostgresDriver};
use crate::sqlite::SqliteDriver;
use crate::store;
use crate::theme::install_theme;
use crate::ui;

#[derive(Clone)]
pub enum ActiveDriver {
    Postgres(PostgresDriver),
    Mysql(MysqlDriver),
    Sqlite(SqliteDriver),
}

impl ActiveDriver {
    pub async fn test_connection(
        config: &ConnectionConfig,
        password: &str,
    ) -> Result<ConnectionTestResult, AppError> {
        match config.kind {
            DbKind::Postgres => PostgresDriver::test_connection(config, password).await,
            DbKind::Mysql => MysqlDriver::test_connection(config, password).await,
            DbKind::Sqlite => SqliteDriver::test_connection(config, password).await,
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
            DbKind::Sqlite => SqliteDriver::connect(config, password)
                .await
                .map(Self::Sqlite),
        }
    }

    pub async fn list_tables(&self) -> Result<Vec<TableInfo>, AppError> {
        match self {
            Self::Postgres(d) => d.list_tables().await,
            Self::Mysql(d) => d.list_tables().await,
            Self::Sqlite(d) => d.list_tables().await,
        }
    }

    pub async fn list_columns(&self, schema: &str, table: &str) -> Result<Vec<ColumnInfo>, AppError> {
        match self {
            Self::Postgres(d) => d.list_columns(schema, table).await,
            Self::Mysql(d) => d.list_columns(schema, table).await,
            Self::Sqlite(d) => d.list_columns(schema, table).await,
        }
    }

    pub async fn describe_table(
        &self,
        schema: &str,
        table: &str,
    ) -> Result<TableStructure, AppError> {
        match self {
            Self::Postgres(d) => d.describe_table(schema, table).await,
            Self::Mysql(d) => d.describe_table(schema, table).await,
            Self::Sqlite(d) => d.describe_table(schema, table).await,
        }
    }

    pub async fn list_processes(&self) -> Result<Vec<ProcessInfo>, AppError> {
        match self {
            Self::Postgres(d) => d.list_processes().await,
            Self::Mysql(d) => d.list_processes().await,
            Self::Sqlite(d) => d.list_processes().await,
        }
    }

    pub async fn cancel_process(&self, id: i64) -> Result<bool, AppError> {
        match self {
            Self::Postgres(d) => d.cancel_process(id).await,
            Self::Mysql(d) => d.cancel_process(id).await,
            Self::Sqlite(d) => d.cancel_process(id).await,
        }
    }

    pub async fn terminate_process(&self, id: i64) -> Result<bool, AppError> {
        match self {
            Self::Postgres(d) => d.terminate_process(id).await,
            Self::Mysql(d) => d.terminate_process(id).await,
            Self::Sqlite(d) => d.terminate_process(id).await,
        }
    }

    pub async fn fetch_table_page(&self, req: &TablePageRequest) -> Result<QueryResult, AppError> {
        match self {
            Self::Postgres(d) => d.fetch_table_page(req).await,
            Self::Mysql(d) => d.fetch_table_page(req).await,
            Self::Sqlite(d) => d.fetch_table_page(req).await,
        }
    }

    pub async fn query(&self, sql: &str) -> Result<QueryResult, AppError> {
        match self {
            Self::Postgres(d) => d.query(sql).await,
            Self::Mysql(d) => d.query(sql).await,
            Self::Sqlite(d) => d.query(sql).await,
        }
    }

    pub async fn apply_changes(&self, changes: &[RowChange]) -> Result<ApplyChangesResult, AppError> {
        match self {
            Self::Postgres(d) => d.apply_changes(changes).await,
            Self::Mysql(d) => d.apply_changes(changes).await,
            Self::Sqlite(d) => d.apply_changes(changes).await,
        }
    }

    pub fn set_write_unlocked(&self, unlocked: bool) {
        match self {
            Self::Postgres(d) => d.set_write_unlocked(unlocked),
            Self::Mysql(d) => d.set_write_unlocked(unlocked),
            Self::Sqlite(d) => d.set_write_unlocked(unlocked),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    DataGrid,
    SqlEditor,
    Connections,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridViewMode {
    Data,
    Structure,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StructureSubTab {
    #[default]
    Columns,
    Indexes,
    ForeignKeys,
    Ddl,
}

#[derive(Clone, Debug)]
pub enum ConnFeedback {
    Info(String),
    Success(String),
    Error(String),
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    pub created_at: Instant,
    pub duration_s: f32,
}

#[derive(Clone, Debug)]
pub struct ResultSnapshot {
    pub sql: String,
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<Vec<String>>,
    pub exec_ms: u64,
    pub payload_bytes: usize,
    pub error: Option<String>,
    pub is_live: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultTabTarget {
    Latest,
    Pinned(usize),
}

#[derive(Clone, Debug)]
pub struct SqlTab {
    pub id: u64,
    pub title: String,
    pub sql: String,
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<Vec<String>>,
    pub exec_ms: u64,
    pub payload_bytes: usize,
    pub running: bool,
    pub error: Option<String>,
    pub is_live: bool,
    pub result_history: Vec<ResultSnapshot>,
    pub result_history_idx: Option<usize>,
    pub pinned_results: Vec<(String, ResultSnapshot)>,
    pub active_result_tab: ResultTabTarget,
}

pub enum AsyncEvent {
    TestFinished(Result<ConnectionTestResult, AppError>),
    ConnectFinished {
        config: ConnectionConfig,
        result: Result<ActiveDriver, AppError>,
    },
    TablesLoaded(Result<Vec<TableInfo>, AppError>),
    ColumnsLoaded {
        table: String,
        result: Result<Vec<ColumnInfo>, AppError>,
    },
    StructureLoaded {
        schema: String,
        table: String,
        result: Result<TableStructure, AppError>,
    },
    SqliteFilePicked(Option<String>),
    ProcessesLoaded(Result<Vec<ProcessInfo>, AppError>),
    ProcessActionFinished {
        id: i64,
        terminate: bool,
        result: Result<bool, AppError>,
    },
    IndexDdlFinished {
        schema: String,
        table: String,
        message: String,
        result: Result<QueryResult, AppError>,
    },
    GlobalSearchProgress {
        done: usize,
        total: usize,
        hits: Vec<crate::global_search::SearchHit>,
    },
    GlobalSearchFinished,
    PageLoaded {
        sql: String,
        table: String,
        result: Result<QueryResult, AppError>,
    },
    ChangesCommitted(Result<ApplyChangesResult, AppError>),
    SqlExecuted {
        tab_id: u64,
        sql: String,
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
    pub ssl_mode: crate::driver::SslMode,
    pub ssl_ca_cert: String,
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
            ssl_mode: crate::driver::SslMode::Prefer,
            ssl_ca_cert: String::new(),
        }
    }
}

impl ConnectionForm {
    pub fn to_config(&self, id: String) -> Result<ConnectionConfig, AppError> {
        if self.kind == DbKind::Sqlite {
            let db_path = self.database.trim().to_string();
            if db_path.is_empty() {
                return Err(AppError::Validation(
                    "Path file SQLite tidak boleh kosong".into(),
                ));
            }
            let name = if self.name.trim().is_empty() {
                std::path::Path::new(&db_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("sqlite_db")
                    .to_string()
            } else {
                self.name.trim().to_string()
            };
            return Ok(ConnectionConfig {
                id,
                name,
                kind: DbKind::Sqlite,
                host: String::new(),
                port: 0,
                database: db_path,
                username: String::new(),
                environment: self.environment,
                ssl_mode: crate::driver::SslMode::Disable,
                ssl_ca_cert: String::new(),
            });
        }
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .map_err(|_| AppError::Validation(i18n::tr().err_port_invalid.into()))?;
        let name = if self.name.trim().is_empty() {
            self.database.trim().to_string()
        } else {
            self.name.trim().to_string()
        };
        let config = ConnectionConfig {
            id,
            name: if name.is_empty() {
                i18n::tr().new_conn_default_name.into()
            } else {
                name
            },
            kind: self.kind,
            host: self.host.trim().to_string(),
            port,
            database: self.database.trim().to_string(),
            username: self.username.trim().to_string(),
            environment: self.environment,
            ssl_mode: self.ssl_mode,
            ssl_ca_cert: self.ssl_ca_cert.trim().to_string(),
        };
        crate::postgres::validate_config(&config)?;
        Ok(config)
    }
}

#[derive(Clone, Debug)]
pub enum PendingConnAction {
    Disconnect,
    DisconnectOne(String),
    ConnectSaved(ConnectionConfig),
}

#[derive(Clone, Debug)]
pub struct ConnectionSession {
    pub sql_tabs: Vec<SqlTab>,
    pub active_sql_tab_id: u64,
    pub next_sql_tab_id: u64,
    pub filters_by_table: HashMap<String, Vec<FilterChip>>,
    pub raw_where_by_table: HashMap<String, String>,
    pub tables: Vec<TableInfo>,
    pub open_tabs: Vec<String>,
    pub active_schema: String,
    pub active_table: String,
    pub live_columns: Vec<ColumnInfo>,
    pub live_rows: Vec<Vec<String>>,
    pub table_columns_cache: HashMap<String, Vec<ColumnInfo>>,
    pub structure_cache: HashMap<(String, String), TableStructure>,
    pub page: usize,
    pub page_size: usize,
    pub page_has_more: bool,
    pub page_exec_ms: u64,
    pub page_payload_bytes: usize,
    pub sort_column: Option<String>,
    pub sort_desc: bool,
    pub hidden_columns: HashSet<String>,
    pub hidden_columns_by_table: HashMap<String, HashSet<String>>,
    pub pending_edits: Vec<PendingEdit>,
    pub pending_deletes: Vec<(String, String, String)>,
    pub pending_inserts: Vec<(String, Vec<(String, String)>)>,
    pub prod_write_unlocked: bool,
    pub privacy_mask_enabled: bool,
}

impl Default for ConnectionSession {
    fn default() -> Self {
        Self {
            sql_tabs: vec![SqlTab {
                id: 1,
                title: "Query 1".into(),
                sql: String::new(),
                columns: Vec::new(),
                rows: Vec::new(),
                exec_ms: 0,
                payload_bytes: 0,
                running: false,
                error: None,
                is_live: false,
                result_history: Vec::new(),
                result_history_idx: None,
                pinned_results: Vec::new(),
                active_result_tab: ResultTabTarget::Latest,
            }],
            active_sql_tab_id: 1,
            next_sql_tab_id: 2,
            filters_by_table: HashMap::new(),
            raw_where_by_table: HashMap::new(),
            tables: Vec::new(),
            open_tabs: Vec::new(),
            active_schema: String::new(),
            active_table: String::new(),
            live_columns: Vec::new(),
            live_rows: Vec::new(),
            table_columns_cache: HashMap::new(),
            structure_cache: HashMap::new(),
            page: 1,
            page_size: 50,
            page_has_more: false,
            page_exec_ms: 0,
            page_payload_bytes: 0,
            sort_column: None,
            sort_desc: false,
            hidden_columns: HashSet::new(),
            hidden_columns_by_table: HashMap::new(),
            pending_edits: Vec::new(),
            pending_deletes: Vec::new(),
            pending_inserts: Vec::new(),
            prod_write_unlocked: false,
            privacy_mask_enabled: false,
        }
    }
}

impl ConnectionSession {
    pub fn total_pending(&self) -> usize {
        self.pending_edits.len() + self.pending_deletes.len() + self.pending_inserts.len()
    }
}

pub struct DbClientApp {
    pub screen: Screen,
    pub grid_view_mode: GridViewMode,
    pub structure_sub_tab: StructureSubTab,
    pub show_inspector: bool,
    pub show_sidebar: bool,
    pub inspected_cell: Option<(String, String, String)>,
    pub inspector_field_search: String,
    pub inspector_row_drafts: HashMap<String, String>,
    pub inspector_draft_pk: Option<String>,
    pub show_add_index: bool,
    pub new_index_name: String,
    pub new_index_cols: Vec<String>,
    pub new_index_unique: bool,
    pub confirm_drop_index: Option<String>,
    pub show_process_list_modal: bool,
    pub processes: Vec<ProcessInfo>,
    pub processes_loading: bool,
    pub processes_error: Option<String>,
    pub process_search: String,
    pub confirm_process_action: Option<(i64, bool)>,
    pub saved_views: Vec<store::TableViewPreset>,
    pub new_view_name: String,
    pub show_global_search_modal: bool,
    pub global_search_query: String,
    pub global_search_exact: bool,
    pub global_search_running: bool,
    pub global_search_progress: (usize, usize),
    pub global_search_results: Vec<crate::global_search::SearchHit>,
    pub global_search_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub global_search_prod_ack: bool,
    pub connections: Vec<ConnectionConfig>,
    pub active_connection_id: String,
    pub active_driver: Option<ActiveDriver>,
    pub live_drivers: HashMap<String, ActiveDriver>,
    pub open_connections: Vec<String>,
    pub is_live_connection: bool,

    pub tables: Vec<TableInfo>,
    pub tables_loading: bool,
    pub tables_error: Option<String>,
    pub table_search: String,
    pub row_search: String,
    pub focus_table_search: bool,
    pub open_tabs: Vec<String>,
    pub active_schema: String,
    pub active_table: String,
    pub page_loading: bool,
    pub page_error: Option<String>,
    pub page_exec_ms: u64,
    pub page_payload_bytes: usize,
    pub query_log: Vec<crate::telemetry::QueryLogEntry>,
    pub show_query_log: bool,
    pub table_columns_cache: HashMap<String, Vec<ColumnInfo>>,
    pub structure_cache: HashMap<(String, String), TableStructure>,
    pub structure_loading: HashSet<(String, String)>,
    pub structure_error: Option<String>,
    pub columns_loading: HashSet<String>,
    pub columns_failed: HashSet<String>,
    pub prod_write_unlocked: bool,
    pub show_unlock_modal: bool,
    pub unlock_password_input: String,
    pub unlock_error: Option<String>,
    pub live_columns: Vec<ColumnInfo>,
    pub live_rows: Vec<Vec<String>>,
    pub pending_page_reload: bool,
    pub filters_by_table: HashMap<String, Vec<FilterChip>>,
    pub raw_where_by_table: HashMap<String, String>,
    pub show_raw_where: bool,
    pub raw_where_draft: String,
    pub next_filter_id: u64,
    pub adding_filter: bool,
    pub new_filter_col: String,
    pub new_filter_op: FilterOp,
    pub new_filter_val: String,
    pub sort_column: Option<String>,
    pub sort_desc: bool,
    pub page: usize,
    pub page_size: usize,
    pub page_has_more: bool,
    pub hidden_columns: HashSet<String>,
    pub hidden_columns_by_table: HashMap<String, HashSet<String>>,
    pub show_col_picker: bool,
    pub show_shortcuts_modal: bool,
    pub show_settings_modal: bool,
    pub pending_edits: Vec<PendingEdit>,
    pub pending_deletes: Vec<(String, String, String)>, // (table, pk_col, pk_val)
    pub pending_inserts: Vec<(String, Vec<(String, String)>)>, // (table, [(col, val)])
    pub adding_row: bool,
    pub new_row_draft: Vec<(String, String)>,
    pub show_diff_drawer: bool,
    pub editing_cell: Option<(String, String, String)>,
    pub selected_row_pk: Option<String>,
    pub status_message: Option<String>,
    pub toast: Option<Toast>,
    pub sparkle_at: Option<Instant>,
    pub sql_finish_flash: HashMap<u64, Instant>,
    pub page_loaded_at: Option<Instant>,
    pub screen_changed_at: Instant,

    // TablePlus-style Cmd+K command palette
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_selected: usize,
    pub palette_opened_at: Instant,

    // SQL Editor multi-tab state
    pub sql_tabs: Vec<SqlTab>,
    pub active_sql_tab_id: u64,
    pub next_sql_tab_id: u64,
    pub sql_history: Vec<QueryHistoryItem>,
    pub sql_history_search: String,
    pub saved_queries: Vec<(String, String)>, // (name, sql)
    pub save_query_name: String,
    pub pinned_tables_by_conn: HashMap<String, HashSet<String>>,
    pub pending_dangerous_sql: Option<(String, String)>, // (sql, reason)
    pub pending_delete_conn: Option<(String, String)>,   // (id, name)
    pub pending_conn_action: Option<PendingConnAction>,
    pub sessions_by_conn: HashMap<String, ConnectionSession>,
    pub workspaces_by_conn: HashMap<String, store::WorkspaceSnapshot>,
    pub workspace_dirty: bool,
    pub workspace_dirty_since: Option<Instant>,
    pub renaming_sql_tab: Option<(u64, String)>,

    // Privacy / PII data masking
    pub mask_rules: Vec<crate::masking::MaskRule>,
    pub mask_on_production: bool,
    pub mask_exports: bool,
    pub privacy_mask_enabled: bool,
    pub new_mask_pattern: String,
    pub new_mask_strategy: crate::masking::MaskStrategy,

    // Connections screen state
    pub conn_form: ConnectionForm,
    pub conn_url_input: String,
    pub editing_conn_id: Option<String>,
    pub conn_feedback: Option<ConnFeedback>,
    pub conn_busy: bool,

    // Demo mode & Kestrel-inspired workbench state
    pub demo_mode: bool,
    pub danger_modal_prod_ack: bool,
    pub sql_results_dock_right: bool,

    // Async runtime bridge
    runtime: Runtime,
    event_tx: Sender<AsyncEvent>,
    event_rx: Receiver<AsyncEvent>,
    running_query_handles: HashMap<u64, tokio::task::AbortHandle>,

    // Native macOS vibrancy backing (no-op on other platforms)
    vibrancy: crate::macos_vibrancy::VibrancyState,
}

impl DbClientApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_demo(cc, false)
    }

    pub fn new_with_demo(cc: &eframe::CreationContext<'_>, demo_mode: bool) -> Self {
        let settings = store::load_settings();
        i18n::set_lang(settings.language);
        crate::theme::set_theme_mode_quiet(settings.theme);
        crate::theme::set_density_mode_quiet(settings.density);
        crate::theme::set_vibrancy_enabled_quiet(settings.vibrancy);
        install_theme(&cc.egui_ctx);
        let vibrancy = crate::macos_vibrancy::attach(cc);

        let runtime = Runtime::new().expect("failed to initialize tokio runtime");
        let (event_tx, event_rx) = mpsc::channel();

        let (saved, start_screen, active_connection_id, is_live, open_conns, tables, live_cols, live_rows, active_schema, active_table, open_tabs, demo_sql_tab) =
            if demo_mode {
                let conns = crate::mock::demo_connections();
                let active = conns[0].id.clone();
                let tables = crate::mock::demo_tables();
                let (cols, rows) = crate::mock::demo_table_data("orders");
                let bytes = crate::telemetry::estimate_rows_bytes(&rows);
                let sql = crate::mock::demo_sql_default().to_string();
                let snap = ResultSnapshot {
                    sql: sql.clone(),
                    columns: cols.clone(),
                    rows: rows.clone(),
                    exec_ms: 14,
                    payload_bytes: bytes,
                    error: None,
                    is_live: true,
                };
                let tab = SqlTab {
                    id: 1,
                    title: "orders.sql".into(),
                    sql,
                    columns: cols.clone(),
                    rows: rows.clone(),
                    exec_ms: 14,
                    payload_bytes: bytes,
                    running: false,
                    error: None,
                    is_live: true,
                    result_history: vec![snap],
                    result_history_idx: Some(0),
                    pinned_results: Vec::new(),
                    active_result_tab: ResultTabTarget::Latest,
                };
                (
                    conns,
                    Screen::DataGrid,
                    active.clone(),
                    true,
                    vec![active],
                    tables,
                    cols,
                    rows,
                    "public".to_string(),
                    "orders".to_string(),
                    vec!["orders".to_string()],
                    tab,
                )
            } else {
                let saved = store::load_connections().unwrap_or_default();
                let tab = SqlTab {
                    id: 1,
                    title: "Query 1".into(),
                    sql: String::new(),
                    columns: Vec::new(),
                    rows: Vec::new(),
                    exec_ms: 0,
                    payload_bytes: 0,
                    running: false,
                    error: None,
                    is_live: false,
                    result_history: Vec::new(),
                    result_history_idx: None,
                    pinned_results: Vec::new(),
                    active_result_tab: ResultTabTarget::Latest,
                };
                // Always launch on Connections so DataGrid and SQL Editor stay scoped inside an active connection.
                (
                    saved,
                    Screen::Connections,
                    String::new(),
                    false,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    String::new(),
                    Vec::new(),
                    tab,
                )
            };

        Self {
            screen: start_screen,
            grid_view_mode: GridViewMode::Data,
            structure_sub_tab: StructureSubTab::Columns,
            show_inspector: false,
            show_sidebar: true,
            inspected_cell: None,
            inspector_field_search: String::new(),
            inspector_row_drafts: HashMap::new(),
            inspector_draft_pk: None,
            show_add_index: false,
            new_index_name: String::new(),
            new_index_cols: Vec::new(),
            new_index_unique: false,
            confirm_drop_index: None,
            show_process_list_modal: false,
            processes: Vec::new(),
            processes_loading: false,
            processes_error: None,
            process_search: String::new(),
            confirm_process_action: None,
            saved_views: if demo_mode {
                Vec::new()
            } else {
                store::load_saved_views()
            },
            new_view_name: String::new(),
            show_global_search_modal: false,
            global_search_query: String::new(),
            global_search_exact: true,
            global_search_running: false,
            global_search_progress: (0, 0),
            global_search_results: Vec::new(),
            global_search_stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            global_search_prod_ack: false,
            connections: saved,
            active_connection_id,
            active_driver: None,
            live_drivers: HashMap::new(),
            open_connections: open_conns,
            is_live_connection: is_live,
            tables,
            tables_loading: false,
            tables_error: None,
            table_search: String::new(),
            row_search: String::new(),
            focus_table_search: false,
            open_tabs,
            active_schema,
            active_table,
            page_loading: false,
            page_error: None,
            page_exec_ms: if demo_mode { 14 } else { 0 },
            page_payload_bytes: if demo_mode {
                crate::telemetry::estimate_rows_bytes(&live_rows)
            } else {
                0
            },
            query_log: Vec::new(),
            show_query_log: false,
            table_columns_cache: HashMap::new(),
            structure_cache: HashMap::new(),
            structure_loading: HashSet::new(),
            structure_error: None,
            columns_loading: HashSet::new(),
            columns_failed: HashSet::new(),
            prod_write_unlocked: false,
            show_unlock_modal: false,
            unlock_password_input: String::new(),
            unlock_error: None,
            live_columns: live_cols,
            live_rows,
            pending_page_reload: false,
            filters_by_table: HashMap::new(),
            raw_where_by_table: HashMap::new(),
            show_raw_where: false,
            raw_where_draft: String::new(),
            next_filter_id: 1,
            adding_filter: false,
            new_filter_col: String::new(),
            new_filter_op: FilterOp::Eq,
            new_filter_val: String::new(),
            sort_column: None,
            sort_desc: false,
            page: 1,
            page_size: 50,
            page_has_more: false,
            hidden_columns: HashSet::new(),
            hidden_columns_by_table: HashMap::new(),
            show_col_picker: false,
            show_shortcuts_modal: false,
            show_settings_modal: false,
            pending_edits: Vec::new(),
            pending_deletes: Vec::new(),
            pending_inserts: Vec::new(),
            adding_row: false,
            new_row_draft: Vec::new(),
            show_diff_drawer: false,
            editing_cell: None,
            selected_row_pk: None,
            status_message: None,
            toast: None,
            sparkle_at: None,
            sql_finish_flash: HashMap::new(),
            page_loaded_at: None,
            screen_changed_at: Instant::now(),
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            palette_opened_at: Instant::now(),
            sql_tabs: vec![demo_sql_tab],
            active_sql_tab_id: 1,
            next_sql_tab_id: 2,
            sql_history: if demo_mode {
                Vec::new()
            } else {
                store::load_history()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|sql| QueryHistoryItem { sql })
                    .collect()
            },
            sql_history_search: String::new(),
            saved_queries: if demo_mode {
                Vec::new()
            } else {
                store::load_saved_queries().unwrap_or_default()
            },
            save_query_name: String::new(),
            pinned_tables_by_conn: if demo_mode {
                HashMap::new()
            } else {
                store::load_pinned_tables()
            },
            pending_dangerous_sql: None,
            pending_delete_conn: None,
            pending_conn_action: None,
            sessions_by_conn: HashMap::new(),
            workspaces_by_conn: if demo_mode {
                HashMap::new()
            } else {
                store::load_workspaces()
            },
            workspace_dirty: false,
            workspace_dirty_since: None,
            renaming_sql_tab: None,
            mask_rules: settings.mask_rules,
            mask_on_production: settings.mask_on_production,
            mask_exports: settings.mask_exports,
            privacy_mask_enabled: false,
            new_mask_pattern: String::new(),
            new_mask_strategy: crate::masking::MaskStrategy::Partial,
            conn_form: ConnectionForm::default(),
            conn_url_input: String::new(),
            editing_conn_id: None,
            conn_feedback: None,
            conn_busy: false,
            demo_mode,
            danger_modal_prod_ack: false,
            sql_results_dock_right: false,
            runtime,
            event_tx,
            event_rx,
            running_query_handles: HashMap::new(),
            vibrancy,
        }
    }

    pub fn active_connection(&self) -> Option<&ConnectionConfig> {
        if !self.is_live_connection || self.active_connection_id.is_empty() {
            return None;
        }
        self.connections
            .iter()
            .find(|c| c.id == self.active_connection_id)
    }

    pub fn set_screen(&mut self, next: Screen) {
        if !self.is_live_connection && matches!(next, Screen::SqlEditor | Screen::DataGrid) {
            self.screen = Screen::Connections;
            self.screen_changed_at = Instant::now();
            self.show_toast(i18n::tr().toast_connect_first, true);
            return;
        }
        if self.screen != next {
            self.screen = next;
            self.screen_changed_at = Instant::now();
        }
    }

    pub fn total_pending_all(&self) -> usize {
        self.pending_edits.len() + self.pending_deletes.len() + self.pending_inserts.len()
    }

    pub fn mark_workspace_dirty(&mut self) {
        if self.active_connection_id.is_empty() {
            return;
        }
        self.workspace_dirty = true;
        self.workspace_dirty_since = Some(Instant::now());
    }

    fn current_workspace_snapshot(&self) -> store::WorkspaceSnapshot {
        store::WorkspaceSnapshot {
            sql_tabs: self
                .sql_tabs
                .iter()
                .map(|t| store::PersistedSqlTab {
                    id: t.id,
                    title: t.title.clone(),
                    sql: t.sql.clone(),
                })
                .collect(),
            active_sql_tab_id: self.active_sql_tab_id,
            next_sql_tab_id: self.next_sql_tab_id,
            open_tabs: self.open_tabs.clone(),
            active_table: self.active_table.clone(),
        }
    }

    pub fn flush_workspace_if_dirty(&mut self, force: bool) {
        if !self.workspace_dirty {
            return;
        }
        if !force
            && self
                .workspace_dirty_since
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(1500))
        {
            return;
        }
        if !self.active_connection_id.is_empty() {
            let snap = self.current_workspace_snapshot();
            self.workspaces_by_conn
                .insert(self.active_connection_id.clone(), snap);
            let _ = store::save_workspaces(&self.workspaces_by_conn);
        }
        self.workspace_dirty = false;
        self.workspace_dirty_since = None;
    }

    pub fn begin_rename_sql_tab(&mut self, id: u64) {
        if let Some(tab) = self.sql_tabs.iter().find(|t| t.id == id) {
            self.renaming_sql_tab = Some((id, tab.title.clone()));
        }
    }

    pub fn rename_sql_tab(&mut self, id: u64, raw_title: &str) {
        let next_title = normalize_sql_tab_title(id, raw_title);
        if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == id)
            && tab.title != next_title
        {
            tab.title = next_title;
            self.mark_workspace_dirty();
        }
        self.renaming_sql_tab = None;
    }

    fn save_current_session(&mut self) {
        if self.active_connection_id.is_empty() {
            return;
        }
        let snap = self.current_workspace_snapshot();
        self.workspaces_by_conn
            .insert(self.active_connection_id.clone(), snap);
        self.workspace_dirty = true;
        self.flush_workspace_if_dirty(true);
        self.sessions_by_conn.insert(
            self.active_connection_id.clone(),
            ConnectionSession {
                sql_tabs: self.sql_tabs.clone(),
                active_sql_tab_id: self.active_sql_tab_id,
                next_sql_tab_id: self.next_sql_tab_id,
                filters_by_table: self.filters_by_table.clone(),
                raw_where_by_table: self.raw_where_by_table.clone(),
                tables: self.tables.clone(),
                open_tabs: self.open_tabs.clone(),
                active_schema: self.active_schema.clone(),
                active_table: self.active_table.clone(),
                live_columns: self.live_columns.clone(),
                live_rows: self.live_rows.clone(),
                table_columns_cache: self.table_columns_cache.clone(),
                structure_cache: self.structure_cache.clone(),
                page: self.page,
                page_size: self.page_size,
                page_has_more: self.page_has_more,
                page_exec_ms: self.page_exec_ms,
                page_payload_bytes: self.page_payload_bytes,
                sort_column: self.sort_column.clone(),
                sort_desc: self.sort_desc,
                hidden_columns: self.hidden_columns.clone(),
                hidden_columns_by_table: self.hidden_columns_by_table.clone(),
                pending_edits: self.pending_edits.clone(),
                pending_deletes: self.pending_deletes.clone(),
                pending_inserts: self.pending_inserts.clone(),
                prod_write_unlocked: self.prod_write_unlocked,
                privacy_mask_enabled: self.privacy_mask_enabled,
            },
        );
    }

    fn load_session_for(&mut self, conn_id: &str) {
        let session = if let Some(in_mem) = self.sessions_by_conn.get(conn_id) {
            in_mem.clone()
        } else if let Some(ws) = self.workspaces_by_conn.get(conn_id) {
            hydrate_session_from_workspace(ws)
        } else {
            ConnectionSession::default()
        };
        self.renaming_sql_tab = None;
        self.sql_tabs = session.sql_tabs;
        self.active_sql_tab_id = session.active_sql_tab_id;
        self.next_sql_tab_id = session.next_sql_tab_id;
        self.filters_by_table = session.filters_by_table;
        self.raw_where_by_table = session.raw_where_by_table;
        self.show_raw_where = false;
        self.raw_where_draft.clear();
        self.tables = session.tables;
        self.open_tabs = session.open_tabs;
        self.active_schema = session.active_schema;
        self.active_table = session.active_table;
        self.live_columns = session.live_columns;
        self.live_rows = session.live_rows;
        self.table_columns_cache = session.table_columns_cache;
        self.structure_cache = session.structure_cache;
        self.structure_loading.clear();
        self.structure_error = None;
        self.page = session.page;
        self.page_size = session.page_size;
        self.page_has_more = session.page_has_more;
        self.page_exec_ms = session.page_exec_ms;
        self.page_payload_bytes = session.page_payload_bytes;
        self.sort_column = session.sort_column;
        self.sort_desc = session.sort_desc;
        self.hidden_columns = session.hidden_columns;
        self.hidden_columns_by_table = session.hidden_columns_by_table;
        self.pending_edits = session.pending_edits;
        self.pending_deletes = session.pending_deletes;
        self.pending_inserts = session.pending_inserts;
        self.prod_write_unlocked = session.prod_write_unlocked;
        self.privacy_mask_enabled = session.privacy_mask_enabled;
    }

    pub fn toggle_privacy_mask(&mut self) {
        self.privacy_mask_enabled = !self.privacy_mask_enabled;
        let msg = if self.privacy_mask_enabled {
            i18n::tr().toast_privacy_mask_on
        } else {
            i18n::tr().toast_privacy_mask_off
        };
        self.show_toast(msg, false);
    }

    pub fn effective_mask_rule(&self, col_name: &str) -> Option<&crate::masking::MaskRule> {
        if !self.privacy_mask_enabled {
            return None;
        }
        crate::masking::match_column_rule(col_name, &self.mask_rules)
    }

    pub fn mask_display_value(&self, col_name: &str, raw: &str) -> String {
        if let Some(rule) = self.effective_mask_rule(col_name) {
            crate::masking::mask_value(raw, rule.strategy)
        } else {
            raw.to_string()
        }
    }

    pub fn exports_masked(&self) -> bool {
        self.privacy_mask_enabled && self.mask_exports
    }

    pub fn mask_export_cell(&self, col_name: &str, raw: &str) -> String {
        if self.exports_masked() {
            self.mask_display_value(col_name, raw)
        } else {
            raw.to_string()
        }
    }

    pub fn mask_rows_for_export(
        &self,
        cols: &[ColumnInfo],
        rows: &[Vec<String>],
    ) -> Vec<Vec<String>> {
        if !self.exports_masked() {
            return rows.to_vec();
        }
        let col_strategies: Vec<Option<crate::masking::MaskStrategy>> = cols
            .iter()
            .map(|c| {
                crate::masking::match_column_rule(&c.name, &self.mask_rules).map(|r| r.strategy)
            })
            .collect();
        rows.iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .map(|(idx, val)| match col_strategies.get(idx).copied().flatten() {
                        Some(strategy) => crate::masking::mask_value(val, strategy),
                        None => val.clone(),
                    })
                    .collect()
            })
            .collect()
    }

    pub fn persist_mask_settings(&self) {
        let mut settings = store::load_settings();
        settings.mask_rules = self.mask_rules.clone();
        settings.mask_on_production = self.mask_on_production;
        settings.mask_exports = self.mask_exports;
        let _ = store::save_settings(&settings);
    }

    pub fn is_connection_open(&self, id: &str) -> bool {
        self.live_drivers.contains_key(id)
    }

    pub fn pending_count_for_conn(&self, id: &str) -> usize {
        if self.is_live_connection && self.active_connection_id == id {
            self.total_pending_all()
        } else {
            self.sessions_by_conn
                .get(id)
                .map_or(0, ConnectionSession::total_pending)
        }
    }

    pub fn switch_to_connection(&mut self, id: &str) {
        let Some(driver) = self.live_drivers.get(id).cloned() else {
            return;
        };
        if self.is_live_connection && self.active_connection_id == id {
            if self.screen == Screen::Connections {
                self.set_screen(Screen::DataGrid);
            }
            return;
        }
        if self.is_live_connection && !self.active_connection_id.is_empty() {
            self.save_current_session();
        }
        self.active_connection_id = id.to_string();
        self.active_driver = Some(driver);
        self.is_live_connection = true;
        self.load_session_for(id);
        self.tables_loading = false;
        self.tables_error = None;
        self.page_loading = false;
        self.page_error = None;
        self.columns_loading.clear();
        self.columns_failed.clear();
        self.adding_row = false;
        self.show_diff_drawer = false;
        self.editing_cell = None;
        self.selected_row_pk = None;
        self.inspected_cell = None;
        if self.screen == Screen::Connections {
            self.set_screen(Screen::DataGrid);
        }
    }

    pub fn request_close_connection(&mut self, id: &str) {
        if !self.is_connection_open(id) {
            return;
        }
        if self.pending_count_for_conn(id) > 0 {
            self.pending_conn_action = Some(PendingConnAction::DisconnectOne(id.to_string()));
        } else {
            self.close_connection(id);
        }
    }

    pub fn close_connection(&mut self, id: &str) {
        let was_active = self.active_connection_id == id;
        self.live_drivers.remove(id);
        self.open_connections.retain(|cid| cid != id);
        self.sessions_by_conn.remove(id);
        self.pending_conn_action = None;

        if was_active {
            if let Some(next_id) = self.open_connections.last().cloned() {
                // Clear active_connection_id so switch_to_connection does not re-save the closed session.
                self.active_connection_id.clear();
                self.active_driver = None;
                self.is_live_connection = false;
                self.switch_to_connection(&next_id);
                self.show_toast(i18n::tr().toast_disconnected, false);
                return;
            }
            self.active_driver = None;
            self.is_live_connection = false;
            self.active_connection_id.clear();
            self.tables.clear();
            self.tables_loading = false;
            self.tables_error = None;
            self.open_tabs.clear();
            self.active_schema.clear();
            self.active_table.clear();
            self.live_columns.clear();
            self.live_rows.clear();
            self.page = 1;
            self.page_has_more = false;
            self.page_loading = false;
            self.page_error = None;
            self.page_payload_bytes = 0;
            self.table_columns_cache.clear();
            self.columns_loading.clear();
            self.columns_failed.clear();
            self.prod_write_unlocked = false;
            self.show_unlock_modal = false;
            self.unlock_password_input.clear();
            self.unlock_error = None;
            self.pending_edits.clear();
            self.pending_deletes.clear();
            self.pending_inserts.clear();
            self.adding_row = false;
            self.show_diff_drawer = false;
            self.editing_cell = None;
            self.selected_row_pk = None;
            self.structure_cache.clear();
            self.structure_loading.clear();
            self.structure_error = None;
            self.inspected_cell = None;
            self.show_inspector = false;
            self.status_message = None;
            self.screen = Screen::Connections;
            self.screen_changed_at = Instant::now();
        }
        self.show_toast(i18n::tr().toast_disconnected, false);
    }

    pub fn request_disconnect(&mut self) {
        if !self.is_live_connection {
            return;
        }
        let id = self.active_connection_id.clone();
        self.request_close_connection(&id);
    }

    pub fn disconnect(&mut self) {
        let id = self.active_connection_id.clone();
        if !id.is_empty() {
            self.close_connection(&id);
        }
    }

    pub fn request_connect_saved(&mut self, config: ConnectionConfig, ctx: Context) {
        // TablePlus-style: clicking an already-open connection switches tabs instantaneously.
        if self.is_connection_open(&config.id) {
            self.switch_to_connection(&config.id);
            return;
        }
        self.start_connect_saved(config, ctx);
    }

    pub fn cancel_edit_connection(&mut self) {
        self.editing_conn_id = None;
        self.conn_form = ConnectionForm::default();
        self.conn_feedback = None;
    }

    pub fn show_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: message.into(),
            is_error,
            created_at: Instant::now(),
            duration_s: if is_error { 3.6 } else { 2.4 },
        });
    }

    pub fn trigger_sparkle(&mut self) {
        self.sparkle_at = Some(Instant::now());
    }

    pub fn toggle_palette(&mut self) {
        self.palette_open = !self.palette_open;
        if self.palette_open {
            self.palette_query.clear();
            self.palette_selected = 0;
            self.palette_opened_at = Instant::now();
        }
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
        self.conn_feedback = Some(ConnFeedback::Info(i18n::testing_connection(
            config.kind.label(),
        )));

        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = ActiveDriver::test_connection(&config, &password).await;
            let _ = tx.send(AsyncEvent::TestFinished(res));
            ctx.request_repaint();
        });
    }

    pub fn start_save_and_connect(&mut self, ctx: Context) {
        let id = self
            .editing_conn_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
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

        // Persist connection metadata in app data dir (replace if editing existing).
        let mut next_conns = self.connections.clone();
        if let Some(pos) = next_conns.iter().position(|c| c.id == config.id) {
            next_conns[pos] = config.clone();
        } else {
            next_conns.push(config.clone());
        }
        if let Err(err) = store::save_connections(&next_conns) {
            self.conn_feedback = Some(ConnFeedback::Error(err.to_string()));
            return;
        }
        self.connections = next_conns;
        self.editing_conn_id = None;

        self.start_connect_with_password(config, password, ctx);
    }

    pub fn load_connection_to_form(&mut self, conn: &ConnectionConfig) {
        self.editing_conn_id = Some(conn.id.clone());
        self.conn_form = ConnectionForm {
            kind: conn.kind,
            name: conn.name.clone(),
            host: conn.host.clone(),
            port: conn.port.to_string(),
            database: conn.database.clone(),
            username: conn.username.clone(),
            password: String::new(),
            environment: conn.environment,
            ssl_mode: conn.ssl_mode,
            ssl_ca_cert: conn.ssl_ca_cert.clone(),
        };
        self.conn_feedback = Some(ConnFeedback::Info(i18n::editing_conn_feedback(&conn.name)));
    }

    pub fn delete_saved_connection(&mut self, id: &str) {
        let was_active = self.is_live_connection && self.active_connection_id == id;
        self.connections.retain(|c| c.id != id);
        let _ = store::save_connections(&self.connections);
        let _ = keychain::delete_password(id);
        self.sessions_by_conn.remove(id);
        if self.workspaces_by_conn.remove(id).is_some() {
            let _ = store::save_workspaces(&self.workspaces_by_conn);
        }
        if self.editing_conn_id.as_deref() == Some(id) {
            self.editing_conn_id = None;
            self.conn_form = ConnectionForm::default();
        }
        if was_active {
            self.disconnect();
        } else if self.active_connection_id == id {
            self.active_connection_id.clear();
        }
        self.show_toast(i18n::tr().toast_conn_deleted, false);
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
        self.conn_feedback = Some(ConnFeedback::Info(i18n::connecting_to(
            &config.name,
            config.kind.label(),
            &config.host,
            config.port,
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

    /// Lazily fetches column metadata for tables referenced in SQL queries so autocomplete
    /// works even for tables that have not been opened in the data grid yet.
    pub fn ensure_columns_loaded(
        &mut self,
        table_refs: &[crate::autocomplete::TableRef],
        ctx: &Context,
    ) {
        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        for r in table_refs {
            let ref_name_low = r.name.to_ascii_lowercase();
            let ref_schema_low = r.schema.as_deref().map(|s| s.to_ascii_lowercase());
            let matched = self.tables.iter().find(|t| {
                t.name.to_ascii_lowercase() == ref_name_low
                    && match ref_schema_low.as_deref() {
                        Some(s) => t.schema.to_ascii_lowercase() == s,
                        None => true,
                    }
            });
            let Some(tbl) = matched.cloned() else {
                continue;
            };
            let key_low = tbl.name.to_ascii_lowercase();
            let already_cached = self
                .table_columns_cache
                .keys()
                .any(|k| k.to_ascii_lowercase() == key_low);
            if already_cached
                || self.columns_loading.contains(&key_low)
                || self.columns_failed.contains(&key_low)
            {
                continue;
            }
            self.columns_loading.insert(key_low);
            let tx = self.event_tx.clone();
            let driver = driver.clone();
            let ctx = ctx.clone();
            let schema = tbl.schema;
            let table = tbl.name;
            self.runtime.spawn(async move {
                let res = driver.list_columns(&schema, &table).await;
                let _ = tx.send(AsyncEvent::ColumnsLoaded { table, result: res });
                ctx.request_repaint();
            });
        }
    }

    pub fn active_structure(&self) -> Option<&TableStructure> {
        if self.active_table.is_empty() {
            return None;
        }
        self.structure_cache
            .get(&(self.active_schema.clone(), self.active_table.clone()))
    }

    pub fn ensure_structure_loaded(&mut self, ctx: &Context) {
        if self.active_table.is_empty() || self.demo_mode {
            return;
        }
        let key = (self.active_schema.clone(), self.active_table.clone());
        if self.structure_cache.contains_key(&key) || self.structure_loading.contains(&key) {
            return;
        }
        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        self.structure_error = None;
        self.structure_loading.insert(key.clone());
        let tx = self.event_tx.clone();
        let ctx = ctx.clone();
        let (schema, table) = key;
        self.runtime.spawn(async move {
            let res = driver.describe_table(&schema, &table).await;
            let _ = tx.send(AsyncEvent::StructureLoaded {
                schema,
                table,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    pub fn refresh_active_structure(&mut self, ctx: &Context) {
        if self.active_table.is_empty() {
            return;
        }
        let key = (self.active_schema.clone(), self.active_table.clone());
        self.structure_cache.remove(&key);
        self.structure_loading.remove(&key);
        self.structure_error = None;
        self.ensure_structure_loaded(ctx);
    }

    /// Opens a native OS file picker for choosing a local SQLite database file without blocking the UI thread.
    pub fn pick_sqlite_file_async(&self, ctx: Context) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            let picked = pick_native_sqlite_file();
            let _ = tx.send(AsyncEvent::SqliteFilePicked(picked));
            ctx.request_repaint();
        });
    }

    /// Executes an index DDL statement (`CREATE INDEX` / `DROP INDEX`) and refreshes table structure metadata.
    pub fn execute_index_ddl(&mut self, sql: String, success_msg: String, ctx: Context) {
        if !self.can_edit_active_table() {
            self.show_toast(
                "Connection is read-only. Unlock writes to modify indexes.",
                true,
            );
            return;
        }
        let Some(driver) = self.active_driver.clone() else {
            self.show_toast(i18n::tr().toast_connect_first, true);
            return;
        };
        let schema = self.active_schema.clone();
        let table = self.active_table.clone();
        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = driver.query(&sql).await;
            let _ = tx.send(AsyncEvent::IndexDdlFinished {
                schema,
                table,
                message: success_msg,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    /// Opens the live Process List / Active Sessions modal and triggers a refresh.
    pub fn open_process_list(&mut self, ctx: &Context) {
        if !self.is_live_connection {
            self.show_toast(i18n::tr().toast_connect_first, true);
            return;
        }
        self.show_process_list_modal = true;
        self.confirm_process_action = None;
        self.refresh_process_list(ctx);
    }

    /// Fetches active server sessions (`pg_stat_activity` / `PROCESSLIST` / SQLite PRAGMAs).
    pub fn refresh_process_list(&mut self, ctx: &Context) {
        if self.demo_mode {
            self.processes_loading = false;
            self.processes_error = None;
            self.processes = vec![
                ProcessInfo {
                    id: 4128,
                    user: "app_worker".into(),
                    database: "shop".into(),
                    client_addr: "10.0.1.42".into(),
                    state: "active".into(),
                    duration_ms: 4820,
                    query: "SELECT * FROM orders WHERE status = 'pending' ORDER BY created_at DESC;".into(),
                },
                ProcessInfo {
                    id: 4091,
                    user: "readonly".into(),
                    database: "shop".into(),
                    client_addr: "10.0.2.15".into(),
                    state: "idle".into(),
                    duration_ms: 12400,
                    query: "SELECT count(*) FROM customers;".into(),
                },
            ];
            return;
        }
        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        self.processes_loading = true;
        self.processes_error = None;
        let tx = self.event_tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let res = driver.list_processes().await;
            let _ = tx.send(AsyncEvent::ProcessesLoaded(res));
            ctx.request_repaint();
        });
    }

    /// Saves the active table's raw WHERE, sort, hidden columns, and page size as a named preset.
    pub fn save_current_table_view(&mut self) {
        if self.active_table.is_empty() {
            return;
        }
        let name = self.new_view_name.trim().to_string();
        if name.is_empty() {
            self.show_toast("Enter a view name first", true);
            return;
        }
        let preset = store::TableViewPreset {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.clone(),
            connection_id: self.active_connection_id.clone(),
            schema: self.active_schema.clone(),
            table: self.active_table.clone(),
            raw_where: self.current_raw_where().map(|s| s.to_string()),
            sort_column: self.sort_column.clone(),
            sort_desc: self.sort_desc,
            hidden_columns: self.hidden_columns.iter().cloned().collect(),
            page_size: self.page_size,
        };
        self.saved_views.push(preset);
        self.new_view_name.clear();
        if !self.demo_mode {
            let _ = store::save_saved_views(&self.saved_views);
        }
        self.show_toast(format!("Saved view '{name}'"), false);
    }

    pub fn apply_table_view(&mut self, view: &store::TableViewPreset) {
        if self.active_table != view.table {
            self.select_table(&view.table);
        }
        if let Some(ref raw) = view.raw_where
            && !raw.trim().is_empty()
        {
            self.raw_where_by_table
                .insert(view.table.clone(), raw.clone());
        } else {
            self.raw_where_by_table.remove(&view.table);
        }
        self.sort_column = view.sort_column.clone();
        self.sort_desc = view.sort_desc;
        self.hidden_columns = view.hidden_columns.iter().cloned().collect();
        self.hidden_columns_by_table
            .insert(view.table.clone(), self.hidden_columns.clone());
        if matches!(view.page_size, 25 | 50 | 100) {
            self.page_size = view.page_size;
        }
        self.page = 1;
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
        self.show_toast(format!("Applied view '{}'", view.name), false);
    }

    pub fn delete_table_view(&mut self, id: &str) {
        self.saved_views.retain(|v| v.id != id);
        if !self.demo_mode {
            let _ = store::save_saved_views(&self.saved_views);
        }
    }

    pub fn stop_global_search(&mut self) {
        self.global_search_stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.global_search_running = false;
    }

    pub fn start_global_search(&mut self, ctx: &Context) {
        let needle = self.global_search_query.trim().to_string();
        if needle.is_empty() {
            self.show_toast("Enter a search term first", true);
            return;
        }
        if !self.is_live_connection {
            self.show_toast(i18n::tr().toast_connect_first, true);
            return;
        }
        let is_prod = self
            .active_connection()
            .is_some_and(|c| c.environment.is_read_only());
        if is_prod && !self.global_search_exact && !self.global_search_prod_ack {
            self.show_toast("Check the production scan acknowledgment first", true);
            return;
        }

        self.global_search_results.clear();
        self.global_search_stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop = self.global_search_stop.clone();

        if self.demo_mode {
            let q_low = needle.to_ascii_lowercase();
            let mut hits = Vec::new();
            for tbl in &self.tables {
                let (cols, rows) = crate::mock::demo_table_data(&tbl.name);
                let pk_idx = cols.iter().position(|c| c.is_primary_key).unwrap_or(0);
                let pk_col = cols.get(pk_idx).map(|c| c.name.clone()).unwrap_or_else(|| "id".into());
                for r in rows {
                    for (ci, val) in r.iter().enumerate() {
                        let matched = if self.global_search_exact {
                            val.eq_ignore_ascii_case(&needle)
                        } else {
                            val.to_ascii_lowercase().contains(&q_low)
                        };
                        if matched {
                            hits.push(crate::global_search::SearchHit {
                                schema: tbl.schema.clone(),
                                table: tbl.name.clone(),
                                column: cols.get(ci).map(|c| c.name.clone()).unwrap_or_default(),
                                pk_column: pk_col.clone(),
                                pk_value: r.get(pk_idx).cloned().unwrap_or_default(),
                                value: val.clone(),
                            });
                        }
                    }
                }
            }
            self.global_search_progress = (self.tables.len(), self.tables.len());
            self.global_search_results = hits;
            self.global_search_running = false;
            return;
        }

        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        let kind = self
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DbKind::Postgres);
        let tables = self.tables.clone();
        let total = tables.len();
        let exact = self.global_search_exact;
        let cols_cache = self.table_columns_cache.clone();
        self.global_search_running = true;
        self.global_search_progress = (0, total);
        let tx = self.event_tx.clone();
        let ctx = ctx.clone();

        self.runtime.spawn(async move {
            let needle_low = needle.to_ascii_lowercase();
            for (idx, tbl) in tables.into_iter().enumerate() {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let cols = if let Some(cached) = cols_cache.get(&tbl.name) {
                    cached.clone()
                } else {
                    driver
                        .list_columns(&tbl.schema, &tbl.name)
                        .await
                        .unwrap_or_default()
                };
                let mut hits = Vec::new();
                if let Some(sql) = crate::global_search::build_table_search_sql(
                    kind,
                    &tbl.schema,
                    &tbl.name,
                    &cols,
                    &needle,
                    exact,
                    5,
                ) && let Ok(res) = driver.query(&sql).await
                {
                    let pk_idx = res
                        .columns
                        .iter()
                        .position(|c| c.is_primary_key)
                        .unwrap_or(0);
                    let pk_col = res
                        .columns
                        .get(pk_idx)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "id".into());
                    for row in res.rows {
                        let pk_val = row
                            .get(pk_idx)
                            .map(|v| match v {
                                serde_json::Value::Null => "NULL".to_string(),
                                serde_json::Value::String(s) => s.clone(),
                                other => other.to_string(),
                            })
                            .unwrap_or_default();
                        for (ci, v) in row.iter().enumerate() {
                            let s = match v {
                                serde_json::Value::Null => "NULL".to_string(),
                                serde_json::Value::String(s) => s.clone(),
                                other => other.to_string(),
                            };
                            let matched = if exact {
                                s.eq_ignore_ascii_case(&needle)
                            } else {
                                s.to_ascii_lowercase().contains(&needle_low)
                            };
                            if matched {
                                hits.push(crate::global_search::SearchHit {
                                    schema: tbl.schema.clone(),
                                    table: tbl.name.clone(),
                                    column: res
                                        .columns
                                        .get(ci)
                                        .map(|c| c.name.clone())
                                        .unwrap_or_default(),
                                    pk_column: pk_col.clone(),
                                    pk_value: pk_val.clone(),
                                    value: s,
                                });
                            }
                        }
                    }
                }
                let _ = tx.send(AsyncEvent::GlobalSearchProgress {
                    done: idx + 1,
                    total,
                    hits,
                });
                ctx.request_repaint();
            }
            let _ = tx.send(AsyncEvent::GlobalSearchFinished);
            ctx.request_repaint();
        });
    }

    /// Cancels a running query (`terminate = false`) or terminates a backend session (`terminate = true`).
    pub fn run_process_action(&mut self, id: i64, terminate: bool, ctx: &Context) {
        if self.demo_mode {
            self.processes.retain(|p| !terminate || p.id != id);
            let label = if terminate { "terminated" } else { "cancelled" };
            self.show_toast(format!("Demo: process {id} {label}"), false);
            return;
        }
        let Some(driver) = self.active_driver.clone() else {
            return;
        };
        let tx = self.event_tx.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let res = if terminate {
                driver.terminate_process(id).await
            } else {
                driver.cancel_process(id).await
            };
            let _ = tx.send(AsyncEvent::ProcessActionFinished {
                id,
                terminate,
                result: res,
            });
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
        let cols = self.active_columns();
        let filters = self
            .current_filters()
            .into_iter()
            .map(|f| {
                let col_meta = cols.iter().find(|c| c.name == f.column);
                TableFilter {
                    column: f.column,
                    operator: f.operator.symbol().to_string(),
                    value: f.value,
                    is_numeric: col_meta.is_some_and(|c| c.is_numeric),
                    data_type: col_meta.map(|c| c.data_type.clone()),
                }
            })
            .collect();
        let raw_where = self
            .current_raw_where()
            .map(str::to_string)
            .filter(|s| !s.trim().is_empty());
        let req = TablePageRequest {
            schema: self.active_schema.clone(),
            table: self.active_table.clone(),
            filters,
            raw_where,
            sort_column: self.sort_column.clone(),
            sort_direction: if self.sort_desc {
                SortDirection::Desc
            } else {
                SortDirection::Asc
            },
            // Request 1 extra row to determine accurately whether a next page exists.
            limit: (self.page_size + 1) as i64,
            offset: ((self.page.saturating_sub(1)) * self.page_size) as i64,
        };
        self.page_loading = true;
        self.page_error = None;
        self.pending_page_reload = false;
        let db_kind = self
            .active_connection()
            .map(|c| c.kind)
            .unwrap_or(DbKind::Postgres);
        let sql_preview = crate::query_builder::build_table_page_sql_for(db_kind, &req)
            .map(|b| b.sql)
            .unwrap_or_else(|_| format!("SELECT * FROM {}.{}", req.schema, req.table));
        let table_name = req.table.clone();
        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            let res = driver.fetch_table_page(&req).await;
            let _ = tx.send(AsyncEvent::PageLoaded {
                sql: sql_preview,
                table: table_name,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    fn poll_async_events(&mut self, ctx: &Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                AsyncEvent::TestFinished(Ok(info)) => {
                    self.conn_busy = false;
                    self.conn_feedback = Some(ConnFeedback::Success(i18n::connected_version(
                        &info.server_version,
                        info.latency_ms,
                    )));
                    self.trigger_sparkle();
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
                    if self.is_live_connection && !self.active_connection_id.is_empty() {
                        self.save_current_session();
                    }
                    let driver_clone = driver.clone();
                    self.live_drivers.insert(config.id.clone(), driver);
                    if !self.open_connections.iter().any(|id| id == &config.id) {
                        self.open_connections.push(config.id.clone());
                    }
                    let had_session = self.sessions_by_conn.contains_key(&config.id);
                    self.active_connection_id = config.id.clone();
                    self.load_session_for(&config.id);
                    if !had_session
                        && self.mask_on_production
                        && config.environment == crate::driver::Environment::Production
                    {
                        self.privacy_mask_enabled = true;
                    }
                    self.active_driver = Some(driver_clone.clone());
                    self.is_live_connection = true;
                    self.conn_feedback = None;
                    let msg = i18n::connected_env(&config.name, config.environment.label());
                    self.status_message = Some(msg.clone());
                    self.show_toast(msg, false);
                    self.trigger_sparkle();
                    self.set_screen(Screen::DataGrid);
                    if self.tables.is_empty() {
                        self.start_load_tables(driver_clone, ctx.clone());
                    }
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
                    self.pending_deletes.clear();
                    self.pending_inserts.clear();
                    self.adding_row = false;
                    self.show_diff_drawer = false;
                    self.editing_cell = None;
                    // Preserve any restored open_tabs that still exist on the server.
                    let restored_tabs: Vec<String> = self
                        .open_tabs
                        .iter()
                        .filter(|name| self.tables.iter().any(|t| &t.name == *name))
                        .cloned()
                        .collect();
                    let restored_active = if !self.active_table.is_empty()
                        && self.tables.iter().any(|t| t.name == self.active_table)
                    {
                        Some(self.active_table.clone())
                    } else {
                        restored_tabs.first().cloned()
                    };
                    self.open_tabs = restored_tabs;
                    if let Some(target) = restored_active {
                        self.select_table(&target);
                        self.pending_page_reload = true;
                    } else if let Some(first) = self.tables.first().cloned() {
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
                AsyncEvent::ColumnsLoaded { table, result } => {
                    let key_low = table.to_ascii_lowercase();
                    self.columns_loading.remove(&key_low);
                    match result {
                        Ok(cols) => {
                            self.columns_failed.remove(&key_low);
                            self.table_columns_cache.insert(table, cols);
                        }
                        Err(_) => {
                            self.columns_failed.insert(key_low);
                        }
                    }
                }
                AsyncEvent::StructureLoaded {
                    schema,
                    table,
                    result,
                } => {
                    let key = (schema, table.clone());
                    self.structure_loading.remove(&key);
                    match result {
                        Ok(structure) => {
                            self.structure_error = None;
                            self.table_columns_cache
                                .insert(table, structure.columns.clone());
                            self.structure_cache.insert(key, structure);
                        }
                        Err(err) => {
                            self.structure_error = Some(err.to_string());
                        }
                    }
                }
                AsyncEvent::SqliteFilePicked(Some(path)) => {
                    let trimmed = path.trim().to_string();
                    if !trimmed.is_empty() {
                        self.conn_form.database = trimmed.clone();
                        if self.conn_form.name.trim().is_empty()
                            && let Some(stem) = std::path::Path::new(&trimmed)
                                .file_stem()
                                .and_then(|s| s.to_str())
                        {
                            self.conn_form.name = stem.to_string();
                        }
                        self.show_toast("SQLite file selected", false);
                    }
                }
                AsyncEvent::SqliteFilePicked(None) => {}
                AsyncEvent::ProcessesLoaded(res) => {
                    self.processes_loading = false;
                    match res {
                        Ok(list) => {
                            self.processes_error = None;
                            self.processes = list;
                        }
                        Err(err) => {
                            self.processes_error = Some(err.to_string());
                        }
                    }
                }
                AsyncEvent::ProcessActionFinished {
                    id,
                    terminate,
                    result,
                } => {
                    match result {
                        Ok(_) => {
                            let verb = if terminate { "terminated" } else { "cancelled" };
                            self.show_toast(format!("Process {id} {verb}"), false);
                            self.refresh_process_list(&ctx);
                        }
                        Err(err) => {
                            self.show_toast(err.to_string(), true);
                        }
                    }
                }
                AsyncEvent::IndexDdlFinished {
                    schema,
                    table,
                    message,
                    result,
                } => match result {
                    Ok(_) => {
                        self.show_add_index = false;
                        self.new_index_name.clear();
                        self.new_index_cols.clear();
                        self.new_index_unique = false;
                        self.confirm_drop_index = None;
                        self.structure_cache.remove(&(schema, table));
                        self.show_toast(message, false);
                        self.ensure_structure_loaded(&ctx);
                    }
                    Err(err) => {
                        self.show_toast(err.to_string(), true);
                    }
                },
                AsyncEvent::GlobalSearchProgress { done, total, hits } => {
                    self.global_search_progress = (done, total);
                    self.global_search_results.extend(hits);
                }
                AsyncEvent::GlobalSearchFinished => {
                    self.global_search_running = false;
                }
                AsyncEvent::PageLoaded {
                    sql,
                    table,
                    result: Ok(result),
                } => {
                    self.page_loading = false;
                    self.page_error = None;
                    self.page_exec_ms = result.execution_ms;
                    self.table_columns_cache
                        .insert(table, result.columns.clone());
                    self.live_columns = result.columns;
                    let mut rows: Vec<Vec<String>> = result
                        .rows
                        .into_iter()
                        .map(|row| row.into_iter().map(json_value_to_display).collect())
                        .collect();
                    if rows.len() > self.page_size {
                        rows.truncate(self.page_size);
                        self.page_has_more = true;
                    } else {
                        self.page_has_more = false;
                    }
                    let bytes = crate::telemetry::estimate_rows_bytes(&rows);
                    self.page_payload_bytes = bytes;
                    let row_count = rows.len();
                    crate::telemetry::push_query_log(
                        &mut self.query_log,
                        crate::telemetry::QueryLogEntry::now(
                            sql,
                            result.execution_ms,
                            row_count,
                            bytes,
                            false,
                        ),
                        crate::telemetry::DEFAULT_QUERY_LOG_CAPACITY,
                    );
                    self.live_rows = rows;
                    self.page_loaded_at = Some(Instant::now());
                }
                AsyncEvent::PageLoaded {
                    sql,
                    result: Err(err),
                    ..
                } => {
                    self.page_loading = false;
                    let msg = err.to_string();
                    crate::telemetry::push_query_log(
                        &mut self.query_log,
                        crate::telemetry::QueryLogEntry::now(sql, 0, 0, 0, true),
                        crate::telemetry::DEFAULT_QUERY_LOG_CAPACITY,
                    );
                    self.show_toast(msg.clone(), true);
                    self.page_error = Some(msg);
                }
                AsyncEvent::ChangesCommitted(Ok(res)) => {
                    self.pending_edits.retain(|e| e.table != self.active_table);
                    self.pending_deletes.retain(|(t, _, _)| t != &self.active_table);
                    self.pending_inserts.retain(|(t, _)| t != &self.active_table);
                    self.adding_row = false;
                    self.show_diff_drawer = false;
                    self.editing_cell = None;
                    self.page_error = None;
                    let msg = i18n::rows_updated_tx(res.affected_rows);
                    self.status_message = Some(msg.clone());
                    self.show_toast(msg, false);
                    self.trigger_sparkle();
                    self.pending_page_reload = true;
                }
                AsyncEvent::ChangesCommitted(Err(err)) => {
                    // Keep staged edits intact so the user can review or discard after rollback.
                    let msg = err.to_string();
                    self.show_toast(msg.clone(), true);
                    self.page_error = Some(msg);
                }
                AsyncEvent::SqlExecuted {
                    tab_id,
                    sql,
                    result,
                } => {
                    self.running_query_handles.remove(&tab_id);
                    if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.running = false;
                        match result {
                            Ok(res) => {
                                tab.error = None;
                                tab.is_live = true;
                                tab.exec_ms = res.execution_ms;
                                tab.columns = res.columns;
                                let rows: Vec<Vec<String>> = res
                                    .rows
                                    .into_iter()
                                    .map(|r| r.into_iter().map(json_value_to_display).collect())
                                    .collect();
                                let bytes = crate::telemetry::estimate_rows_bytes(&rows);
                                let row_count = rows.len();
                                tab.payload_bytes = bytes;
                                tab.rows = rows.clone();
                                let snap = ResultSnapshot {
                                    sql: sql.clone(),
                                    columns: tab.columns.clone(),
                                    rows,
                                    exec_ms: res.execution_ms,
                                    payload_bytes: bytes,
                                    error: None,
                                    is_live: true,
                                };
                                if let Some(idx) = tab.result_history_idx {
                                    if idx + 1 < tab.result_history.len() {
                                        tab.result_history.truncate(idx + 1);
                                    }
                                }
                                tab.result_history.push(snap);
                                if tab.result_history.len() > 10 {
                                    let excess = tab.result_history.len() - 10;
                                    tab.result_history.drain(0..excess);
                                }
                                tab.result_history_idx = Some(tab.result_history.len() - 1);
                                tab.active_result_tab = ResultTabTarget::Latest;
                                crate::telemetry::push_query_log(
                                    &mut self.query_log,
                                    crate::telemetry::QueryLogEntry::now(
                                        sql,
                                        res.execution_ms,
                                        row_count,
                                        bytes,
                                        false,
                                    ),
                                    crate::telemetry::DEFAULT_QUERY_LOG_CAPACITY,
                                );
                                self.sql_finish_flash.insert(tab_id, Instant::now());
                            }
                            Err(err) => {
                                let msg = err.to_string();
                                crate::telemetry::push_query_log(
                                    &mut self.query_log,
                                    crate::telemetry::QueryLogEntry::now(sql, 0, 0, 0, true),
                                    crate::telemetry::DEFAULT_QUERY_LOG_CAPACITY,
                                );
                                tab.error = Some(msg.clone());
                                self.show_toast(msg, true);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn is_effective_read_only(&self) -> bool {
        self.active_connection()
            .is_some_and(|c| c.environment.is_read_only())
            && !self.prod_write_unlocked
    }

    pub fn request_toggle_production_write(&mut self) {
        if self.prod_write_unlocked {
            self.prod_write_unlocked = false;
            if let Some(driver) = &self.active_driver {
                driver.set_write_unlocked(false);
            }
            self.show_toast(i18n::tr().toast_prod_locked, false);
        } else {
            self.show_unlock_modal = true;
            self.unlock_password_input.clear();
            self.unlock_error = None;
        }
    }

    pub fn submit_production_unlock(&mut self) {
        let Some(conn_id) = self.active_connection().map(|c| c.id.clone()) else {
            self.unlock_error = Some(i18n::tr().err_no_active_conn.into());
            return;
        };
        match keychain::get_password(&conn_id) {
            Ok(stored) => match crate::telemetry::verify_production_unlock_password(
                stored.as_deref(),
                &self.unlock_password_input,
            ) {
                Ok(()) => {
                    self.prod_write_unlocked = true;
                    if let Some(driver) = &self.active_driver {
                        driver.set_write_unlocked(true);
                    }
                    self.show_unlock_modal = false;
                    self.unlock_password_input.clear();
                    self.unlock_error = None;
                    self.show_toast(i18n::tr().toast_prod_unlocked, false);
                }
                Err(msg) => {
                    self.unlock_error = Some(msg.into());
                }
            },
            Err(err) => {
                self.unlock_error = Some(i18n::keychain_read_error(&err.to_string()));
            }
        }
    }

    pub fn can_edit_active_table(&self) -> bool {
        if !self.is_live_connection {
            return false;
        }
        if self.is_effective_read_only() {
            return false;
        }
        self.tables
            .iter()
            .find(|t| t.name == self.active_table)
            .is_some_and(|t| t.has_primary_key)
    }

    pub fn active_columns(&self) -> Vec<ColumnInfo> {
        self.live_columns.clone()
    }

    pub fn visible_columns(&self) -> Vec<(usize, ColumnInfo)> {
        self.live_columns
            .iter()
            .enumerate()
            .filter(|(_, c)| !self.hidden_columns.contains(&c.name))
            .map(|(i, c)| (i, c.clone()))
            .collect()
    }

    pub fn close_table_tab(&mut self, table: &str) {
        if let Some(pos) = self.open_tabs.iter().position(|t| t == table) {
            self.open_tabs.remove(pos);
            if self.active_table == table {
                if let Some(next) = self
                    .open_tabs
                    .get(pos.min(self.open_tabs.len().saturating_sub(1)))
                    .cloned()
                {
                    self.select_table(&next);
                } else {
                    self.active_table.clear();
                    self.live_columns.clear();
                    self.live_rows.clear();
                }
            }
            self.mark_workspace_dirty();
        }
    }

    pub fn close_other_table_tabs(&mut self, keep: &str) {
        self.open_tabs.retain(|t| t == keep);
        if self.active_table != keep && self.open_tabs.iter().any(|t| t == keep) {
            self.select_table(keep);
        }
        self.mark_workspace_dirty();
    }

    pub fn close_right_table_tabs(&mut self, table: &str) {
        if let Some(pos) = self.open_tabs.iter().position(|t| t == table) {
            self.open_tabs.truncate(pos + 1);
            if !self.open_tabs.iter().any(|t| t == &self.active_table) {
                self.select_table(table);
            }
            self.mark_workspace_dirty();
        }
    }

    pub fn close_left_table_tabs(&mut self, table: &str) {
        if let Some(pos) = self.open_tabs.iter().position(|t| t == table) {
            self.open_tabs.drain(0..pos);
            if !self.open_tabs.iter().any(|t| t == &self.active_table) {
                self.select_table(table);
            }
            self.mark_workspace_dirty();
        }
    }

    pub fn close_all_table_tabs(&mut self) {
        self.open_tabs.clear();
        self.active_table.clear();
        self.live_columns.clear();
        self.live_rows.clear();
        self.mark_workspace_dirty();
    }

    pub fn save_current_query(&mut self) {
        let sql = self.active_sql_tab().sql.trim().to_string();
        if sql.is_empty() {
            self.show_toast(i18n::tr().toast_sql_empty, true);
            return;
        }
        let name = if self.save_query_name.trim().is_empty() {
            format!("Query #{}", self.saved_queries.len() + 1)
        } else {
            self.save_query_name.trim().to_string()
        };
        self.saved_queries.retain(|(n, _)| n != &name);
        self.saved_queries.insert(0, (name.clone(), sql));
        let _ = store::save_saved_queries(&self.saved_queries);
        self.save_query_name.clear();
        self.show_toast(i18n::saved_query_toast(&name), false);
    }

    pub fn remove_saved_query(&mut self, name: &str) {
        self.saved_queries.retain(|(n, _)| n != name);
        let _ = store::save_saved_queries(&self.saved_queries);
    }

    pub fn select_table(&mut self, table: &str) {
        if !self.active_table.is_empty() {
            self.hidden_columns_by_table
                .insert(self.active_table.clone(), self.hidden_columns.clone());
        }
        if let Some(info) = self.tables.iter().find(|t| t.name == table) {
            self.active_schema = info.schema.clone();
        }
        self.active_table = table.to_string();
        self.page = 1;
        self.hidden_columns = self
            .hidden_columns_by_table
            .get(table)
            .cloned()
            .unwrap_or_default();
        self.show_col_picker = false;
        self.editing_cell = None;
        self.selected_row_pk = None;
        self.inspected_cell = None;
        self.adding_row = false;
        self.show_diff_drawer = false;
        self.adding_filter = false;
        self.sort_column = None;
        self.sort_desc = false;
        if !self.open_tabs.iter().any(|t| t == table) {
            self.open_tabs.push(table.to_string());
        }
        self.mark_workspace_dirty();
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

    pub fn current_raw_where(&self) -> Option<&str> {
        self.raw_where_by_table
            .get(&self.active_table)
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
    }

    pub fn apply_raw_where(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.raw_where_by_table.remove(&self.active_table);
        } else {
            self.raw_where_by_table
                .insert(self.active_table.clone(), trimmed.to_string());
        }
        self.show_raw_where = false;
        self.page = 1;
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
    }

    pub fn clear_raw_where(&mut self) {
        self.raw_where_by_table.remove(&self.active_table);
        self.raw_where_draft.clear();
        self.show_raw_where = false;
        self.page = 1;
        if self.is_live_connection {
            self.pending_page_reload = true;
        }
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

    pub fn current_table_deletes(&self) -> Vec<(String, String)> {
        self.pending_deletes
            .iter()
            .filter(|(t, _, _)| t == &self.active_table)
            .map(|(_, pk_col, pk_val)| (pk_col.clone(), pk_val.clone()))
            .collect()
    }

    pub fn current_table_inserts(&self) -> Vec<Vec<(String, String)>> {
        self.pending_inserts
            .iter()
            .filter(|(t, _)| t == &self.active_table)
            .map(|(_, vals)| vals.clone())
            .collect()
    }

    pub fn total_pending_for_active(&self) -> usize {
        self.current_table_edits().len()
            + self.current_table_deletes().len()
            + self.current_table_inserts().len()
    }

    pub fn is_table_dirty(&self, table: &str) -> bool {
        self.pending_edits.iter().any(|e| e.table == table)
            || self.pending_deletes.iter().any(|(t, _, _)| t == table)
            || self.pending_inserts.iter().any(|(t, _)| t == table)
    }

    pub fn is_table_pinned(&self, schema: &str, table: &str) -> bool {
        let key = format!("{schema}.{table}");
        self.pinned_tables_by_conn
            .get(&self.active_connection_id)
            .is_some_and(|set| set.contains(&key))
    }

    pub fn toggle_pin_table(&mut self, schema: &str, table: &str) {
        if self.active_connection_id.is_empty() {
            return;
        }
        let key = format!("{schema}.{table}");
        let set = self
            .pinned_tables_by_conn
            .entry(self.active_connection_id.clone())
            .or_default();
        let pinned = if set.remove(&key) {
            false
        } else {
            set.insert(key);
            true
        };
        let _ = store::save_pinned_tables(&self.pinned_tables_by_conn);
        let msg = if pinned {
            format!("Pinned '{table}'")
        } else {
            format!("Unpinned '{table}'")
        };
        self.show_toast(msg, false);
    }

    pub fn is_row_deleted(&self, row_pk: &str) -> bool {
        self.pending_deletes
            .iter()
            .any(|(t, _, pk)| t == &self.active_table && pk == row_pk)
    }

    pub fn toggle_delete_row(&mut self, row_pk: &str) {
        if !self.can_edit_active_table() {
            return;
        }
        let cols = self.active_columns();
        let Some(pk_col) = cols.iter().find(|c| c.is_primary_key).map(|c| c.name.clone()) else {
            return;
        };
        if let Some(pos) = self
            .pending_deletes
            .iter()
            .position(|(t, _, pk)| t == &self.active_table && pk == row_pk)
        {
            self.pending_deletes.remove(pos);
        } else {
            self.pending_deletes
                .push((self.active_table.clone(), pk_col, row_pk.to_string()));
        }
    }

    pub fn start_add_row(&mut self) {
        if !self.can_edit_active_table() {
            return;
        }
        let cols = self.active_columns();
        self.new_row_draft = cols
            .into_iter()
            .map(|c| (c.name, String::new()))
            .collect();
        self.adding_row = true;
    }

    pub fn start_duplicate_row(&mut self, row_pk: &str) {
        if !self.can_edit_active_table() {
            return;
        }
        let cols = self.active_columns();
        let Some(pk_idx) = cols.iter().position(|c| c.is_primary_key) else {
            return;
        };
        let Some(source) = self
            .live_rows
            .iter()
            .find(|r| r.get(pk_idx).map(String::as_str) == Some(row_pk))
            .cloned()
        else {
            return;
        };
        self.new_row_draft = cols
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let val = if c.is_primary_key {
                    String::new()
                } else {
                    source
                        .get(i)
                        .filter(|v| v.as_str() != "NULL")
                        .cloned()
                        .unwrap_or_default()
                };
                (c.name.clone(), val)
            })
            .collect();
        self.adding_row = true;
    }

    pub fn stage_insert_row(&mut self) {
        let non_empty: Vec<(String, String)> = self
            .new_row_draft
            .iter()
            .filter(|(_, v)| !v.trim().is_empty())
            .cloned()
            .collect();
        if non_empty.is_empty() {
            self.show_toast(i18n::tr().toast_need_one_col, true);
            return;
        }
        self.pending_inserts
            .push((self.active_table.clone(), non_empty));
        self.adding_row = false;
        self.new_row_draft.clear();
        self.show_toast(i18n::tr().toast_row_staged, false);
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
        let old_val = self
            .live_rows
            .iter()
            .find(|r| r.get(pk_idx).map(String::as_str) == Some(row_pk))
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
        self.pending_deletes.retain(|(t, _, _)| t != &self.active_table);
        self.pending_inserts.retain(|(t, _)| t != &self.active_table);
        self.adding_row = false;
        self.show_diff_drawer = false;
        self.editing_cell = None;
    }

    pub fn commit_pending_edits(&mut self, ctx: &Context) {
        if !self.can_edit_active_table() {
            self.page_error = Some(AppError::ReadOnlyConnection.to_string());
            return;
        }
        let edits = self.current_table_edits();
        let deletes = self.current_table_deletes();
        let inserts = self.current_table_inserts();
        if edits.is_empty() && deletes.is_empty() && inserts.is_empty() {
            return;
        }

        if let Some(driver) = self.active_driver.clone()
            && self.is_live_connection
        {
            let cols = self.active_columns();
            let mut changes = group_edits_to_row_changes(
                &self.active_schema,
                &self.active_table,
                &cols,
                &edits,
            );
            for (pk_col, pk_val) in deletes {
                let pk_is_num = cols
                    .iter()
                    .find(|c| c.name == pk_col)
                    .is_some_and(|c| c.is_numeric);
                changes.push(RowChange::Delete {
                    schema: self.active_schema.clone(),
                    table: self.active_table.clone(),
                    primary_key: vec![(
                        pk_col,
                        parse_edit_value(&pk_val, pk_is_num || pk_val.parse::<i64>().is_ok()),
                    )],
                });
            }
            for vals in inserts {
                let values = vals
                    .into_iter()
                    .map(|(col_name, raw)| {
                        let is_num = cols
                            .iter()
                            .find(|c| c.name == col_name)
                            .is_some_and(|c| c.is_numeric);
                        (col_name, parse_edit_value(&raw, is_num))
                    })
                    .collect();
                changes.push(RowChange::Insert {
                    schema: self.active_schema.clone(),
                    table: self.active_table.clone(),
                    values,
                });
            }
            let tx = self.event_tx.clone();
            let ctx = ctx.clone();
            self.runtime.spawn(async move {
                let res = driver.apply_changes(&changes).await;
                let _ = tx.send(AsyncEvent::ChangesCommitted(res));
                ctx.request_repaint();
            });
            return;
        }

        self.show_toast(i18n::tr().toast_connect_first, true);
    }

    pub fn patched_live_rows(&self) -> Vec<(String, Vec<String>)> {
        let cols = &self.live_columns;
        let pk_idx = cols.iter().position(|c| c.is_primary_key).unwrap_or(0);
        self.live_rows
            .iter()
            .map(|row| {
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
                (row_pk, patched)
            })
            .collect()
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

    pub fn import_connections(&mut self, incoming: Vec<ConnectionConfig>) -> usize {
        let mut added = 0usize;
        let base_ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        for mut cfg in incoming {
            let duplicate = self.connections.iter().any(|existing| {
                existing.kind == cfg.kind
                    && existing.host.eq_ignore_ascii_case(&cfg.host)
                    && existing.port == cfg.port
                    && existing.database == cfg.database
                    && existing.username == cfg.username
            });
            if duplicate {
                continue;
            }
            cfg.id = format!("imp-{base_ts}-{added}");
            self.connections.push(cfg);
            added += 1;
        }
        if added > 0 && !self.demo_mode {
            let _ = store::save_connections(&self.connections);
        }
        added
    }

    pub fn navigate_result_history(&mut self, back: bool) {
        let tab = self.active_sql_tab_mut();
        if tab.result_history.is_empty() {
            return;
        }
        let cur = tab.result_history_idx.unwrap_or(tab.result_history.len() - 1);
        let next = if back {
            cur.saturating_sub(1)
        } else {
            (cur + 1).min(tab.result_history.len() - 1)
        };
        tab.result_history_idx = Some(next);
        tab.active_result_tab = ResultTabTarget::Latest;
        let snap = tab.result_history[next].clone();
        tab.columns = snap.columns;
        tab.rows = snap.rows;
        tab.exec_ms = snap.exec_ms;
        tab.payload_bytes = snap.payload_bytes;
        tab.error = snap.error;
        tab.is_live = snap.is_live;
    }

    pub fn pin_current_result(&mut self) {
        let tab = self.active_sql_tab_mut();
        if !tab.is_live {
            return;
        }
        let label = format!("Pin {}", tab.pinned_results.len() + 1);
        let snap = ResultSnapshot {
            sql: tab.sql.clone(),
            columns: tab.columns.clone(),
            rows: tab.rows.clone(),
            exec_ms: tab.exec_ms,
            payload_bytes: tab.payload_bytes,
            error: tab.error.clone(),
            is_live: tab.is_live,
        };
        tab.pinned_results.push((label, snap));
        tab.active_result_tab = ResultTabTarget::Pinned(tab.pinned_results.len() - 1);
    }

    pub fn unpin_result(&mut self, idx: usize) {
        let tab = self.active_sql_tab_mut();
        if idx < tab.pinned_results.len() {
            tab.pinned_results.remove(idx);
            tab.active_result_tab = match tab.active_result_tab {
                ResultTabTarget::Pinned(cur) if cur == idx => ResultTabTarget::Latest,
                ResultTabTarget::Pinned(cur) if cur > idx => ResultTabTarget::Pinned(cur - 1),
                other => other,
            };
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
            payload_bytes: 0,
            running: false,
            error: None,
            is_live: self.is_live_connection,
            result_history: Vec::new(),
            result_history_idx: None,
            pinned_results: Vec::new(),
            active_result_tab: ResultTabTarget::Latest,
        });
        self.active_sql_tab_id = id;
        self.mark_workspace_dirty();
    }

    pub fn duplicate_active_sql_tab(&mut self) {
        let src = self.active_sql_tab().clone();
        let id = self.next_sql_tab_id;
        self.next_sql_tab_id += 1;
        self.sql_tabs.push(SqlTab {
            id,
            title: format!("Query {id}"),
            sql: src.sql,
            columns: src.columns,
            rows: src.rows,
            exec_ms: src.exec_ms,
            payload_bytes: src.payload_bytes,
            running: false,
            error: None,
            is_live: src.is_live,
            result_history: src.result_history,
            result_history_idx: src.result_history_idx,
            pinned_results: Vec::new(),
            active_result_tab: ResultTabTarget::Latest,
        });
        self.active_sql_tab_id = id;
        self.mark_workspace_dirty();
        self.show_toast(i18n::tr().toast_tab_duplicated, false);
    }

    pub fn clear_sql_history(&mut self) {
        self.sql_history.clear();
        let _ = store::save_history(&[]);
        self.show_toast(i18n::tr().toast_history_cleared, false);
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
            if self.renaming_sql_tab.as_ref().is_some_and(|(rid, _)| *rid == id) {
                self.renaming_sql_tab = None;
            }
            self.mark_workspace_dirty();
        }
    }

    pub fn close_other_sql_tabs(&mut self, keep_id: u64) {
        self.sql_tabs.retain(|t| t.id == keep_id);
        if !self.sql_tabs.is_empty() {
            self.active_sql_tab_id = keep_id;
        }
        self.renaming_sql_tab = None;
        self.mark_workspace_dirty();
    }

    pub fn close_right_sql_tabs(&mut self, id: u64) {
        if let Some(pos) = self.sql_tabs.iter().position(|t| t.id == id) {
            self.sql_tabs.truncate(pos + 1);
            if !self.sql_tabs.iter().any(|t| t.id == self.active_sql_tab_id) {
                self.active_sql_tab_id = id;
            }
            self.renaming_sql_tab = None;
            self.mark_workspace_dirty();
        }
    }

    pub fn close_left_sql_tabs(&mut self, id: u64) {
        if let Some(pos) = self.sql_tabs.iter().position(|t| t.id == id) {
            self.sql_tabs.drain(0..pos);
            if !self.sql_tabs.iter().any(|t| t.id == self.active_sql_tab_id) {
                self.active_sql_tab_id = id;
            }
            self.renaming_sql_tab = None;
            self.mark_workspace_dirty();
        }
    }

    pub fn run_sql_editor(&mut self, ctx: &Context) {
        let sql_raw = self.active_sql_tab().sql.clone();
        self.run_sql_text(ctx, sql_raw);
    }

    pub fn run_sql_text(&mut self, ctx: &Context, sql_raw: String) {
        if let Some(reason) = ui::fx::destructive_sql_reason(&sql_raw) {
            self.pending_dangerous_sql = Some((sql_raw, reason.to_string()));
            return;
        }
        self.execute_sql_confirmed(ctx, sql_raw);
    }

    pub fn execute_sql_confirmed(&mut self, ctx: &Context, sql_raw: String) {
        let tab_id = self.active_sql_tab().id;
        let compact = sql_raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if compact.is_empty() {
            return;
        }

        // Update and persist query history (deduplicated, newest first, max 25).
        self.sql_history.retain(|h| h.sql != compact);
        self.sql_history.insert(0, QueryHistoryItem { sql: compact });
        self.sql_history.truncate(25);
        if !self.demo_mode {
            let serialized: Vec<String> = self.sql_history.iter().map(|h| h.sql.clone()).collect();
            let _ = store::save_history(&serialized);
        }

        if self.demo_mode {
            let lower = sql_raw.to_ascii_lowercase();
            let tbl = if lower.contains("customer") {
                "customers"
            } else if lower.contains("product") {
                "products"
            } else {
                "orders"
            };
            let (cols, rows) = crate::mock::demo_table_data(tbl);
            let bytes = crate::telemetry::estimate_rows_bytes(&rows);
            let snap = ResultSnapshot {
                sql: sql_raw,
                columns: cols.clone(),
                rows: rows.clone(),
                exec_ms: 11,
                payload_bytes: bytes,
                error: None,
                is_live: true,
            };
            if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.columns = cols;
                tab.rows = rows;
                tab.exec_ms = 11;
                tab.payload_bytes = bytes;
                tab.error = None;
                tab.is_live = true;
                tab.running = false;
                if let Some(idx) = tab.result_history_idx {
                    if idx + 1 < tab.result_history.len() {
                        tab.result_history.truncate(idx + 1);
                    }
                }
                tab.result_history.push(snap);
                tab.result_history_idx = Some(tab.result_history.len() - 1);
                tab.active_result_tab = ResultTabTarget::Latest;
            }
            self.sql_finish_flash.insert(tab_id, Instant::now());
            self.show_toast("Demo mode: showing sample result rows", false);
            return;
        }

        if let Some(driver) = self.active_driver.clone()
            && self.is_live_connection
        {
            if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.running = true;
                tab.error = None;
            }
            let tx = self.event_tx.clone();
            let ctx = ctx.clone();
            let sql_log = sql_raw.clone();
            if let Some(prev) = self.running_query_handles.remove(&tab_id) {
                prev.abort();
            }
            let handle = self.runtime.spawn(async move {
                let result = driver.query(&sql_raw).await;
                let _ = tx.send(AsyncEvent::SqlExecuted {
                    tab_id,
                    sql: sql_log,
                    result,
                });
                ctx.request_repaint();
            });
            self.running_query_handles
                .insert(tab_id, handle.abort_handle());
            return;
        }

        self.show_toast(i18n::tr().toast_connect_first_sql, true);
    }

    /// Cancels an in-flight SQL query on the given tab by aborting its Tokio task handle.
    pub fn cancel_sql_tab(&mut self, tab_id: u64) {
        if let Some(handle) = self.running_query_handles.remove(&tab_id) {
            handle.abort();
        }
        if let Some(tab) = self.sql_tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.running = false;
        }
        self.show_toast("Query cancelled", false);
    }

    fn handle_global_shortcuts(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::K))
        }) {
            self.toggle_palette();
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::Slash))
        }) {
            self.show_shortcuts_modal = !self.show_shortcuts_modal;
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::Comma))
        }) {
            self.show_settings_modal = !self.show_settings_modal;
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::E))
        }) {
            self.set_screen(Screen::SqlEditor);
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::N))
        }) {
            self.set_screen(Screen::Connections);
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::R))
        }) {
            if self.is_live_connection && !self.active_table.is_empty() {
                let key = (self.active_schema.clone(), self.active_table.clone());
                self.structure_cache.remove(&key);
                self.structure_loading.remove(&key);
                self.pending_page_reload = true;
                self.show_toast(i18n::refreshing_table_toast(&self.active_table), false);
            }
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                egui::Key::F,
            ))
        }) {
            if self.is_live_connection {
                self.show_global_search_modal = true;
            }
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                egui::Key::M,
            ))
        }) {
            self.toggle_privacy_mask();
        } else if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, egui::Key::P))
        }) {
            if self.is_live_connection {
                self.toggle_palette();
            }
        }
    }
}

#[cfg(test)]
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
        FilterOp::In => target
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|v| raw.eq_ignore_ascii_case(v)),
        FilterOp::IsNull => raw.eq_ignore_ascii_case("NULL"),
        FilterOp::IsNotNull => !raw.eq_ignore_ascii_case("NULL"),
    }
}

fn pick_native_sqlite_file() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args([
                "-e",
                "POSIX path of (choose file with prompt \"Select SQLite database file\")",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Select SQLite database file",
                "--file-filter=SQLite databases | *.db *.sqlite *.sqlite3",
                "--file-filter=All files | *",
            ])
            .output()
            && out.status.success()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        if let Ok(out) = std::process::Command::new("kdialog")
            .args([
                "--getopenfilename",
                ".",
                "*.db *.sqlite *.sqlite3|SQLite databases",
            ])
            .output()
            && out.status.success()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Filter = 'SQLite (*.db;*.sqlite;*.sqlite3)|*.db;*.sqlite;*.sqlite3|All files (*.*)|*.*'; if ($f.ShowDialog() -eq 'OK') { Write-Output $f.FileName }";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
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

/// Normalizes a renamed SQL tab title, falling back to `"Query {id}"` if empty.
pub fn normalize_sql_tab_title(id: u64, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        format!("Query {id}")
    } else {
        trimmed.to_string()
    }
}

/// Builds a fresh in-memory `ConnectionSession` from a persisted `WorkspaceSnapshot`.
/// Always guarantees at least one SQL tab and a valid `active_sql_tab_id` / `next_sql_tab_id`.
pub fn hydrate_session_from_workspace(ws: &store::WorkspaceSnapshot) -> ConnectionSession {
    let mut sql_tabs: Vec<SqlTab> = ws
        .sql_tabs
        .iter()
        .map(|t| SqlTab {
            id: t.id,
            title: normalize_sql_tab_title(t.id, &t.title),
            sql: t.sql.clone(),
            columns: Vec::new(),
            rows: Vec::new(),
            exec_ms: 0,
            payload_bytes: 0,
            running: false,
            error: None,
            is_live: false,
            result_history: Vec::new(),
            result_history_idx: None,
            pinned_results: Vec::new(),
            active_result_tab: ResultTabTarget::Latest,
        })
        .collect();

    if sql_tabs.is_empty() {
        sql_tabs.push(SqlTab {
            id: 1,
            title: "Query 1".into(),
            sql: String::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            exec_ms: 0,
            payload_bytes: 0,
            running: false,
            error: None,
            is_live: false,
            result_history: Vec::new(),
            result_history_idx: None,
            pinned_results: Vec::new(),
            active_result_tab: ResultTabTarget::Latest,
        });
    }

    let active_sql_tab_id = if sql_tabs.iter().any(|t| t.id == ws.active_sql_tab_id) {
        ws.active_sql_tab_id
    } else {
        sql_tabs[0].id
    };
    let max_id = sql_tabs.iter().map(|t| t.id).max().unwrap_or(1);
    let next_sql_tab_id = ws.next_sql_tab_id.max(max_id + 1).max(2);

    ConnectionSession {
        sql_tabs,
        active_sql_tab_id,
        next_sql_tab_id,
        open_tabs: ws.open_tabs.clone(),
        active_table: ws.active_table.clone(),
        ..ConnectionSession::default()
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
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let bg = crate::theme::palette().bg;
        [
            bg.r() as f32 / 255.0,
            bg.g() as f32 / 255.0,
            bg.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.vibrancy.sync(crate::theme::theme_mode(), false);
        let ctx = ui.ctx().clone();
        self.poll_async_events(&ctx);
        self.flush_workspace_if_dirty(false);
        if self.pending_page_reload && self.is_live_connection {
            self.start_load_page(ctx.clone());
        }
        self.handle_global_shortcuts(&ctx);

        match self.screen {
            Screen::DataGrid => ui::data_grid::show(self, ui),
            Screen::SqlEditor => ui::sql_editor::show(self, ui),
            Screen::Connections => ui::connections::show(self, ui),
        }

        // TablePlus-style animated Cmd+K Command Palette
        ui::palette::show(self, &ctx);

        // Keyboard shortcuts cheat-sheet overlay (Cmd+/)
        ui::fx::show_shortcuts_modal(&ctx, &mut self.show_shortcuts_modal);

        // TablePlus-style Settings dialog (Cmd+,)
        ui::fx::show_settings_modal(self, &ctx);

        // Production write unlock modal (verifies against OS Keychain password)
        if self.show_unlock_modal {
            let p = crate::theme::palette();
            let neo = crate::theme::is_neo();
            let bw = crate::theme::border_width();
            let mut close_modal = false;
            let mut submit_unlock = false;
            egui::Area::new(egui::Id::unique("prod_unlock_backdrop"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::Pos2::ZERO)
                .show(&ctx, |ui| {
                    let screen = ctx.content_rect();
                    ui.painter().rect_filled(
                        screen,
                        egui::CornerRadius::ZERO,
                        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                    );
                    let (_r, _resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                });
            egui::Area::new(egui::Id::unique("prod_unlock_card"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(p.bg)
                        .stroke(egui::Stroke::new(bw, p.badge_prod_bg))
                        .corner_radius(egui::CornerRadius::same(if neo { 0 } else { 8 }))
                        .inner_margin(egui::Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_width(380.0);
                            ui.label(
                                egui::RichText::new(i18n::tr().unlock_title)
                                    .font(crate::theme::font_sans_semibold(14.5))
                                    .color(p.text),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(i18n::tr().unlock_desc)
                                .font(crate::theme::font_sans_medium(crate::theme::font::SMALL))
                                .color(p.secondary),
                            );
                            ui.add_space(10.0);
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut self.unlock_password_input)
                                    .password(true)
                                    .hint_text(i18n::tr().unlock_hint)
                                    .font(crate::theme::font_mono(crate::theme::font::MONO))
                                    .desired_width(f32::INFINITY)
                                    .min_size(egui::Vec2::new(0.0, crate::theme::control_h() + 4.0))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .margin(egui::Margin::symmetric(crate::theme::size::PAD_X as i8, 0)),
                            );
                            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                submit_unlock = true;
                            }
                            if let Some(err) = &self.unlock_error {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(err)
                                        .font(crate::theme::font_sans_medium(crate::theme::font::SMALL))
                                        .color(egui::Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                                );
                            }
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::theme::primary_button(ui, i18n::tr().unlock_confirm)
                                        .clicked()
                                    {
                                        submit_unlock = true;
                                    }
                                    if crate::theme::secondary_button(ui, i18n::tr().cancel)
                                        .clicked()
                                    {
                                        close_modal = true;
                                    }
                                });
                            });
                        });
                });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || close_modal {
                self.show_unlock_modal = false;
                self.unlock_password_input.clear();
                self.unlock_error = None;
            } else if submit_unlock {
                self.submit_production_unlock();
            }
        }

        // Destructive SQL confirmation guard modal
        let is_prod = self
            .active_connection()
            .is_some_and(|c| c.environment.is_read_only());
        if let Some((sql, reason)) = self.pending_dangerous_sql.clone()
            && let Some(confirmed) = ui::fx::show_destructive_sql_modal(
                &ctx,
                &sql,
                &reason,
                is_prod,
                &mut self.danger_modal_prod_ack,
            )
        {
            self.pending_dangerous_sql = None;
            if confirmed {
                self.execute_sql_confirmed(&ctx, sql);
            }
        }

        // Delete saved connection confirmation modal
        if let Some((conn_id, conn_name)) = self.pending_delete_conn.clone()
            && let Some(confirmed) = ui::fx::show_confirm_modal(
                &ctx,
                "delete_conn_modal",
                i18n::tr().delete_conn_title,
                &i18n::delete_conn_message(&conn_name),
                i18n::tr().delete,
                true,
            )
        {
            self.pending_delete_conn = None;
            if confirmed {
                self.delete_saved_connection(&conn_id);
            }
        }

        // Live Process List / Active Sessions modal
        if self.show_process_list_modal {
            ui::fx::show_process_list_modal(self, &ctx);
        }

        // Global Cross-Table Data Search modal (Cmd+Shift+F)
        if self.show_global_search_modal {
            ui::fx::show_global_search_modal(self, &ctx);
        }

        // Uncommitted staging changes confirmation modal before disconnect/switch
        if let Some(action) = self.pending_conn_action.clone() {
            let count = match &action {
                PendingConnAction::DisconnectOne(id) => self.pending_count_for_conn(id),
                _ => self.total_pending_all(),
            };
            let title = match &action {
                PendingConnAction::Disconnect | PendingConnAction::DisconnectOne(_) => {
                    i18n::tr().pending_disconnect_title
                }
                PendingConnAction::ConnectSaved(_) => i18n::tr().pending_switch_title,
            };
            let confirm_lbl = match &action {
                PendingConnAction::Disconnect | PendingConnAction::DisconnectOne(_) => {
                    i18n::tr().pending_disconnect_btn
                }
                PendingConnAction::ConnectSaved(_) => i18n::tr().pending_switch_btn,
            };
            if let Some(confirmed) = ui::fx::show_confirm_modal(
                &ctx,
                "pending_changes_nav_modal",
                title,
                &i18n::pending_changes_nav_message(count),
                confirm_lbl,
                true,
            ) {
                self.pending_conn_action = None;
                if confirmed {
                    match action {
                        PendingConnAction::Disconnect => self.disconnect(),
                        PendingConnAction::DisconnectOne(id) => self.close_connection(&id),
                        PendingConnAction::ConnectSaved(cfg) => {
                            self.pending_edits.clear();
                            self.pending_deletes.clear();
                            self.pending_inserts.clear();
                            self.start_connect_saved(cfg, ctx.clone());
                        }
                    }
                }
            }
        }

        // Celebratory sparkle burst on successful commit / connect
        if let Some(at) = self.sparkle_at {
            let screen = ctx.content_rect();
            let origin = egui::pos2(screen.right() - 120.0, screen.bottom() - 68.0);
            if ui::fx::sparkle_burst(&ctx, origin, at.elapsed().as_secs_f32()) {
                self.sparkle_at = None;
            }
        }

        // Global floating animated toast overlay
        if let Some(toast) = &self.toast {
            let elapsed = toast.created_at.elapsed().as_secs_f32();
            if ui::fx::show_toast(&ctx, &toast.message, toast.is_error, elapsed, toast.duration_s) {
                self.toast = None;
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_workspace_if_dirty(true);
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
        let cols = vec![
            ColumnInfo { name: "id".into(), data_type: "integer".into(), is_primary_key: true, is_numeric: true, ..Default::default() },
            ColumnInfo { name: "customer".into(), data_type: "text".into(), is_primary_key: false, is_numeric: false, ..Default::default() },
            ColumnInfo { name: "status".into(), data_type: "text".into(), is_primary_key: false, is_numeric: false, ..Default::default() },
            ColumnInfo { name: "total".into(), data_type: "numeric".into(), is_primary_key: false, is_numeric: true, ..Default::default() },
            ColumnInfo { name: "created_at".into(), data_type: "timestamptz".into(), is_primary_key: false, is_numeric: false, ..Default::default() },
        ];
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

    #[test]
    fn normalize_sql_tab_title_trims_and_falls_back() {
        assert_eq!(normalize_sql_tab_title(3, "  slow-orders  "), "slow-orders");
        assert_eq!(normalize_sql_tab_title(3, "   "), "Query 3");
        assert_eq!(normalize_sql_tab_title(7, ""), "Query 7");
    }

    #[test]
    fn hydrate_session_from_workspace_handles_empty_and_invalid_active() {
        let empty = store::WorkspaceSnapshot::default();
        let hydrated_empty = hydrate_session_from_workspace(&empty);
        assert_eq!(hydrated_empty.sql_tabs.len(), 1);
        assert_eq!(hydrated_empty.active_sql_tab_id, 1);
        assert_eq!(hydrated_empty.next_sql_tab_id, 2);

        let ws = store::WorkspaceSnapshot {
            sql_tabs: vec![
                store::PersistedSqlTab {
                    id: 4,
                    title: "  revenue ".into(),
                    sql: "SELECT 1".into(),
                },
                store::PersistedSqlTab {
                    id: 9,
                    title: "".into(),
                    sql: "SELECT 2".into(),
                },
            ],
            active_sql_tab_id: 999, // invalid
            next_sql_tab_id: 2,     // stale
            open_tabs: vec!["orders".into()],
            active_table: "orders".into(),
        };
        let hydrated = hydrate_session_from_workspace(&ws);
        assert_eq!(hydrated.sql_tabs.len(), 2);
        assert_eq!(hydrated.sql_tabs[0].title, "revenue");
        assert_eq!(hydrated.sql_tabs[1].title, "Query 9");
        assert_eq!(hydrated.active_sql_tab_id, 4);
        assert_eq!(hydrated.next_sql_tab_id, 10);
        assert_eq!(hydrated.open_tabs, vec!["orders"]);
        assert_eq!(hydrated.active_table, "orders");
    }
}
