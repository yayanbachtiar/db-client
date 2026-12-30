//! Lightweight compile-time i18n module (`en` default, `id` supported; ready for `ar` later).

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Id,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Id => "ID",
        }
    }

    pub fn full_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Id => "Bahasa Indonesia",
        }
    }

    pub fn is_rtl(self) -> bool {
        // Ready for future Arabic (`Language::Ar`) support.
        false
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Id,
            Self::Id => Self::En,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            Self::En => 0,
            Self::Id => 1,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Id,
            _ => Self::En,
        }
    }
}

static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0); // 0 = En (default)

pub fn lang() -> Language {
    Language::from_u8(ACTIVE_LANG.load(Ordering::Relaxed))
}

pub fn set_lang(next: Language) {
    ACTIVE_LANG.store(next.to_u8(), Ordering::Relaxed);
}

pub fn tr() -> &'static Strings {
    match lang() {
        Language::En => &EN,
        Language::Id => &ID,
    }
}

pub struct Strings {
    // Common
    pub cancel: &'static str,
    pub delete: &'static str,
    pub edit: &'static str,
    pub save: &'static str,
    pub copy: &'static str,
    pub clear: &'static str,
    pub apply: &'static str,
    pub disconnect: &'static str,
    pub connect: &'static str,
    pub back: &'static str,
    pub read_only: &'static str,
    pub write_unlocked: &'static str,
    pub write_unlock_hover_lock: &'static str,
    pub write_unlock_hover_open: &'static str,
    pub show_query: &'static str,
    pub hide_query: &'static str,
    pub show_query_log_hover: &'static str,
    pub close_tab: &'static str,
    pub rename_tab: &'static str,
    pub pal_rename_sql_tab: &'static str,
    pub close_others: &'static str,
    pub close_to_right: &'static str,
    pub close_to_left: &'static str,
    pub close_all_tabs: &'static str,
    pub copy_table_name: &'static str,
    pub copied_latest_query: &'static str,
    pub copy_latest: &'static str,
    pub query_log_empty: &'static str,
    pub not_connected: &'static str,

    // Theme & toggles
    pub switch_to_clean: &'static str,
    pub switch_to_neo: &'static str,
    pub density_compact_hover: &'static str,
    pub density_comfortable_hover: &'static str,
    pub lang_toggle_hover: &'static str,

    // Connections screen
    pub new_connection_hover: &'static str,
    pub search_connections_hint: &'static str,
    pub saved_connections: &'static str,
    pub no_saved_connections: &'static str,
    pub no_matching_connections: &'static str,
    pub conn_card_hover: &'static str,
    pub import_from_url: &'static str,
    pub fill: &'static str,
    pub url_parsed_toast: &'static str,
    pub url_invalid_toast: &'static str,
    pub database_engine: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub port: &'static str,
    pub database: &'static str,
    pub user: &'static str,
    pub password: &'static str,
    pub password_keychain_hint: &'static str,
    pub environment: &'static str,
    pub env_prod_readonly: &'static str,
    pub connecting: &'static str,
    pub save_and_connect: &'static str,
    pub test_connection: &'static str,
    pub cancel_edit: &'static str,

    // Data Grid
    pub data_grid: &'static str,
    pub sql_editor: &'static str,
    pub connections: &'static str,
    pub open_command_palette: &'static str,
    pub keyboard_shortcuts: &'static str,
    pub loading_schema: &'static str,
    pub no_tables_found: &'static str,
    pub no_tables_disconnected: &'static str,
    pub tab_data: &'static str,
    pub tab_structure: &'static str,
    pub add_row: &'static str,
    pub prev_page: &'static str,
    pub next_page: &'static str,
    pub discard: &'static str,
    pub diff: &'static str,
    pub close_diff: &'static str,
    pub diff_preview_title: &'static str,
    pub cell_inspector: &'static str,
    pub json_pretty_detected: &'static str,
    pub value_copied_toast: &'static str,
    pub update_sql_copied: &'static str,
    pub delete_sql_copied: &'static str,
    pub inspector_empty: &'static str,
    pub filter_value_hint: &'static str,
    pub filter_in_hint: &'static str,
    pub raw_where_hint: &'static str,
    pub add_filter: &'static str,
    pub inspector: &'static str,
    pub inspector_active: &'static str,
    pub inspector_hover: &'static str,
    pub columns: &'static str,
    pub columns_active: &'static str,
    pub columns_hover: &'static str,
    pub columns_label: &'static str,
    pub export: &'static str,
    pub export_hover: &'static str,
    pub copy_csv: &'static str,
    pub copy_json: &'static str,
    pub copy_sql_insert: &'static str,
    pub undo_delete: &'static str,
    pub duplicate: &'static str,
    pub copied_one_row_json: &'static str,
    pub search_page_hint: &'static str,
    pub show_all: &'static str,
    pub add_row_staging_title: &'static str,
    pub add_to_staging: &'static str,
    pub not_connected_title: &'static str,
    pub not_connected_subtitle: &'static str,
    pub connect_database: &'static str,
    pub copy_create_ddl: &'static str,
    pub create_ddl_copied: &'static str,
    pub col_column: &'static str,
    pub col_data_type: &'static str,
    pub col_key: &'static str,
    pub col_numeric: &'static str,
    pub no_open_table_title: &'static str,
    pub no_open_table_subtitle: &'static str,
    pub refresh_table_hover: &'static str,

    // SQL Editor
    pub running_ellipsis: &'static str,
    pub run_all: &'static str,
    pub run_current_hover: &'static str,
    pub run_all_hover: &'static str,
    pub explain: &'static str,
    pub explain_hover: &'static str,
    pub filter_results_hint: &'static str,
    pub copy_error: &'static str,
    pub error_copied_toast: &'static str,
    pub copy_stmt: &'static str,
    pub stmt_copied_toast: &'static str,
    pub format: &'static str,
    pub sql_formatted_toast: &'static str,
    pub duplicate_tab: &'static str,
    pub clear_editor: &'static str,
    pub saved_queries: &'static str,
    pub bookmark_name_hint: &'static str,
    pub history: &'static str,
    pub search_history_hint: &'static str,
    pub no_history_yet: &'static str,
    pub no_matching_history: &'static str,
    pub use_query: &'static str,
    pub snippet_label: &'static str,
    pub sql_editor_hint: &'static str,
    pub running_query: &'static str,
    pub query_failed: &'static str,
    pub ready_to_run: &'static str,
    pub no_query_results_title: &'static str,
    pub no_query_results_subtitle: &'static str,

    // Command Palette
    pub cat_action: &'static str,
    pub cat_theme: &'static str,
    pub cat_help: &'static str,
    pub cat_table: &'static str,
    pub cat_connection: &'static str,
    pub pal_open_grid: &'static str,
    pub pal_open_sql: &'static str,
    pub pal_new_sql_tab: &'static str,
    pub pal_disconnect: &'static str,
    pub pal_manage_conn: &'static str,
    pub pal_toggle_inspector: &'static str,
    pub pal_toggle_structure: &'static str,
    pub pal_shortcuts: &'static str,
    pub pal_search_hint: &'static str,
    pub pal_no_results: &'static str,
    pub pal_footer_hint: &'static str,

    // Modals & Guards
    pub danger_title: &'static str,
    pub danger_run_anyway: &'static str,
    pub danger_drop: &'static str,
    pub danger_truncate: &'static str,
    pub danger_delete_all: &'static str,
    pub danger_update_all: &'static str,
    pub unlock_title: &'static str,
    pub unlock_desc: &'static str,
    pub unlock_hint: &'static str,
    pub unlock_confirm: &'static str,
    pub delete_conn_title: &'static str,
    pub pending_disconnect_title: &'static str,
    pub pending_switch_title: &'static str,
    pub pending_disconnect_btn: &'static str,
    pub pending_switch_btn: &'static str,

    // Shortcuts modal descriptions
    pub sc_palette: &'static str,
    pub sc_search_tables: &'static str,
    pub sc_sql_editor: &'static str,
    pub sc_connections: &'static str,
    pub sc_refresh: &'static str,
    pub sc_commit: &'static str,
    pub sc_run_sql: &'static str,
    pub sc_cheatsheet: &'static str,
    pub sc_edit_cell: &'static str,
    pub sc_copy_cell: &'static str,
    pub sc_privacy_mask: &'static str,

    // Privacy Masking
    pub toast_privacy_mask_on: &'static str,
    pub toast_privacy_mask_off: &'static str,
    pub toast_masked_edit_blocked: &'static str,
    pub pal_privacy_mask_on: &'static str,
    pub pal_privacy_mask_off: &'static str,
    pub masked_suffix: &'static str,

    // App feedback / toasts / errors
    pub toast_connect_first: &'static str,
    pub toast_connect_first_sql: &'static str,
    pub toast_disconnected: &'static str,
    pub toast_conn_deleted: &'static str,
    pub toast_prod_locked: &'static str,
    pub toast_prod_unlocked: &'static str,
    pub toast_sql_empty: &'static str,
    pub toast_need_one_col: &'static str,
    pub toast_row_staged: &'static str,
    pub toast_tab_duplicated: &'static str,
    pub toast_history_cleared: &'static str,
    pub err_no_active_conn: &'static str,
    pub err_port_invalid: &'static str,
    pub new_conn_default_name: &'static str,
}

pub const EN: Strings = Strings {
    cancel: "Cancel",
    delete: "Delete",
    edit: "Edit",
    save: "Save",
    copy: "Copy",
    clear: "Clear",
    apply: "Apply",
    disconnect: "Disconnect",
    connect: "Connect",
    back: "‹ Back",
    read_only: "read-only",
    write_unlocked: "WRITE UNLOCKED",
    write_unlock_hover_lock: "Click to lock back to read-only",
    write_unlock_hover_open: "Click to temporarily unlock write access (Keychain verification)",
    show_query: "Show Query",
    hide_query: "Hide Query",
    show_query_log_hover: "Show/hide last SQL query & stats",
    close_tab: "Close Tab",
    rename_tab: "Rename Tab",
    pal_rename_sql_tab: "Rename Active SQL Tab",
    close_others: "Close Others",
    close_to_right: "Close to the Right",
    close_to_left: "Close to the Left",
    close_all_tabs: "Close All Tabs",
    copy_table_name: "Copy Table Name",
    copied_latest_query: "Latest query copied",
    copy_latest: "Copy Latest",
    query_log_empty: "No queries executed in this session yet.",
    not_connected: "Not connected",

    switch_to_clean: "Switch to Clean Light",
    switch_to_neo: "Switch to Neo-Brutalism",
    density_compact_hover: "Density: Compact (24px) — click for Comfortable (28px)",
    density_comfortable_hover: "Density: Comfortable (28px) — click for Compact (24px)",
    lang_toggle_hover: "Language: English — click for Bahasa Indonesia",

    new_connection_hover: "New connection",
    search_connections_hint: "Search connections...",
    saved_connections: "Saved connections",
    no_saved_connections: "No saved connections yet.\nAdd a new connection on the right.",
    no_matching_connections: "No matching connections.",
    conn_card_hover: "Double-click to connect · Right-click for menu",
    import_from_url: "Import from URL (optional)",
    fill: "Fill",
    url_parsed_toast: "URL parsed into form!",
    url_invalid_toast: "URL must start with postgres:// or mysql://",
    database_engine: "Database Engine",
    name: "Name",
    host: "Host",
    port: "Port",
    database: "Database",
    user: "User",
    password: "Password",
    password_keychain_hint: "Stored in Keychain",
    environment: "Environment",
    env_prod_readonly: "production (read-only)",
    connecting: "Connecting...",
    save_and_connect: "Save and connect",
    test_connection: "Test connection",
    cancel_edit: "Cancel Edit",

    data_grid: "‹ Data grid",
    sql_editor: "SQL editor",
    connections: "Connections",
    open_command_palette: "Open Command Palette",
    keyboard_shortcuts: "Keyboard shortcuts",
    loading_schema: "Loading schema & tables...",
    no_tables_found: "No tables found",
    no_tables_disconnected: "No tables yet. Connect to a database first.",
    tab_data: "Data",
    tab_structure: "Structure",
    add_row: "+ Row",
    prev_page: "Previous page",
    next_page: "Next page",
    discard: "Discard",
    diff: "Diff",
    close_diff: "Close Diff",
    diff_preview_title: "Pending Changes Diff (1 Transaction)",
    cell_inspector: "Cell Inspector",
    json_pretty_detected: "JSON detected (pretty-printed)",
    value_copied_toast: "Value copied to clipboard",
    update_sql_copied: "UPDATE SQL copied",
    delete_sql_copied: "DELETE SQL copied",
    inspector_empty: "Click a cell in the table to view or edit its details here.",
    filter_value_hint: "value...",
    filter_in_hint: "a, b, c...",
    raw_where_hint: "status = 'paid' AND total > 100",
    add_filter: "+ Filter",
    inspector: "Inspector",
    inspector_active: "● Inspector",
    inspector_hover: "Show/hide cell details",
    columns: "Columns",
    columns_active: "● Columns",
    columns_hover: "Choose visible columns",
    columns_label: "Columns:",
    export: "Export   ",
    export_hover: "Copy results as CSV, JSON, or SQL INSERT",
    copy_csv: "Copy CSV",
    copy_json: "Copy JSON",
    copy_sql_insert: "Copy SQL INSERT",
    undo_delete: "Undo Delete",
    duplicate: "Duplicate",
    copied_one_row_json: "1 row copied as JSON",
    search_page_hint: "Search page...",
    show_all: "Show all",
    add_row_staging_title: "Add New Row (staging)",
    add_to_staging: "Add to Staging",
    not_connected_title: "Not connected to a database",
    not_connected_subtitle: "Choose a saved connection or create a new PostgreSQL / MySQL connection.",
    connect_database: "Connect database",
    copy_create_ddl: "Copy CREATE DDL",
    create_ddl_copied: "CREATE TABLE DDL copied",
    col_column: "Column",
    col_data_type: "Data Type",
    col_key: "Key",
    col_numeric: "Numeric",
    no_open_table_title: "No table open",
    no_open_table_subtitle: "Select a table from the left sidebar or open SQL Editor to run a query.",
    refresh_table_hover: "Refresh table (Cmd+R)",

    running_ellipsis: "Running...",
    run_all: "Run All",
    run_current_hover: "Run selected SQL or statement at cursor (Cmd+Enter)",
    run_all_hover: "Run all statements in this tab sequentially on one connection (Cmd+Shift+Enter)",
    explain: "Explain",
    explain_hover: "Run EXPLAIN on the selected SQL or statement at cursor",
    filter_results_hint: "Filter results...",
    copy_error: "Copy Error",
    error_copied_toast: "Error message copied",
    copy_stmt: "Copy Stmt",
    stmt_copied_toast: "Active statement copied",
    format: "Format",
    sql_formatted_toast: "SQL formatted",
    duplicate_tab: "Duplicate Tab",
    clear_editor: "Clear",
    saved_queries: "Saved",
    bookmark_name_hint: "Bookmark name...",
    history: "History",
    search_history_hint: "Search history...",
    no_history_yet: "No query history yet.",
    no_matching_history: "No matching history.",
    use_query: "Use ›",
    snippet_label: "Snippet:",
    sql_editor_hint: "Write your SQL query here... (Alt+Space / Ctrl+Space for autocomplete)",
    running_query: "Running query...",
    query_failed: "Query failed",
    ready_to_run: "Ready to run query",
    no_query_results_title: "No query results yet",
    no_query_results_subtitle: "Write SQL and press Run to see the results.",

    cat_action: "Action",
    cat_theme: "Theme",
    cat_help: "Help",
    cat_table: "Table",
    cat_connection: "Conn",
    pal_open_grid: "Open Data Grid",
    pal_open_sql: "Open SQL Editor",
    pal_new_sql_tab: "New SQL Query tab",
    pal_disconnect: "Disconnect active connection",
    pal_manage_conn: "Manage / New connection",
    pal_toggle_inspector: "Toggle Cell Inspector",
    pal_toggle_structure: "Toggle Data / Structure view",
    pal_shortcuts: "Keyboard Shortcuts",
    pal_search_hint: "Search tables, connections, or commands...",
    pal_no_results: "No matching results",
    pal_footer_hint: "↑↓ Navigate  ·  Enter Select  ·  Esc Close",

    danger_title: "⚠ Confirm Destructive Query",
    danger_run_anyway: "Run Anyway",
    danger_drop: "DROP statements can permanently delete database objects.",
    danger_truncate: "TRUNCATE will empty the entire table.",
    danger_delete_all: "DELETE without WHERE will delete ALL rows in the table.",
    danger_update_all: "UPDATE without WHERE will modify ALL rows in the table.",
    unlock_title: "Unlock Production Write",
    unlock_desc: "Enter the connection password stored in Keychain to temporarily unlock write access for this session. It will lock automatically on disconnect.",
    unlock_hint: "Connection password (Keychain)",
    unlock_confirm: "Verify & Unlock",
    delete_conn_title: "Delete Saved Connection",
    pending_disconnect_title: "Disconnect?",
    pending_switch_title: "Switch Connection?",
    pending_disconnect_btn: "Disconnect & Discard",
    pending_switch_btn: "Switch & Discard",

    sc_palette: "Open Command Palette",
    sc_search_tables: "Search tables in sidebar",
    sc_sql_editor: "Open SQL Editor",
    sc_connections: "Open Connections screen",
    sc_refresh: "Refresh active table",
    sc_commit: "Commit staged changes",
    sc_run_sql: "Run SQL query",
    sc_cheatsheet: "Show this cheat-sheet",
    sc_edit_cell: "Edit cell value inline",
    sc_copy_cell: "Copy cell value + toast",
    sc_privacy_mask: "Toggle privacy data masking",

    toast_privacy_mask_on: "Privacy Mode ON — sensitive columns masked",
    toast_privacy_mask_off: "Privacy Mode OFF — showing real values",
    toast_masked_edit_blocked: "Disable Privacy Mode (Cmd+Shift+M) to edit masked column",
    pal_privacy_mask_on: "Enable Privacy Mask",
    pal_privacy_mask_off: "Disable Privacy Mask",
    masked_suffix: " (masked)",

    toast_connect_first: "Connect to a database first",
    toast_connect_first_sql: "Connect to a database first to run SQL",
    toast_disconnected: "Disconnected",
    toast_conn_deleted: "Saved connection deleted",
    toast_prod_locked: "Production connection locked back to read-only",
    toast_prod_unlocked: "Production write access temporarily unlocked for this session",
    toast_sql_empty: "SQL editor is empty",
    toast_need_one_col: "Fill in at least 1 column to add a row",
    toast_row_staged: "New row added to staging",
    toast_tab_duplicated: "SQL tab duplicated",
    toast_history_cleared: "Query history cleared",
    err_no_active_conn: "No active connection.",
    err_port_invalid: "Port must be a number between 1–65535",
    new_conn_default_name: "new_connection",
};

pub const ID: Strings = Strings {
    cancel: "Batal",
    delete: "Hapus",
    edit: "Edit",
    save: "Simpan",
    copy: "Salin",
    clear: "Bersihkan",
    apply: "Terapkan",
    disconnect: "Putus",
    connect: "Hubungkan",
    back: "‹ Kembali",
    read_only: "read-only",
    write_unlocked: "WRITE UNLOCKED",
    write_unlock_hover_lock: "Klik untuk mengunci kembali ke read-only",
    write_unlock_hover_open: "Klik untuk membuka akses write sementara (verifikasi Keychain)",
    show_query: "Show Query",
    hide_query: "Hide Query",
    show_query_log_hover: "Tampilkan/sembunyikan log query terakhir",
    close_tab: "Tutup Tab",
    rename_tab: "Ubah Nama Tab",
    pal_rename_sql_tab: "Ubah Nama Tab SQL Aktif",
    close_others: "Tutup Lainnya",
    close_to_right: "Tutup di Kanan",
    close_to_left: "Tutup di Kiri",
    close_all_tabs: "Tutup Semua Tab",
    copy_table_name: "Salin Nama Tabel",
    copied_latest_query: "Query terakhir disalin",
    copy_latest: "Salin Terakhir",
    query_log_empty: "Belum ada query yang dieksekusi pada sesi ini.",
    not_connected: "Tidak terhubung",

    switch_to_clean: "Ganti ke Clean Light",
    switch_to_neo: "Ganti ke Neo-Brutalism",
    density_compact_hover: "Kerapatan: Compact (24px) — klik untuk Comfortable (28px)",
    density_comfortable_hover: "Kerapatan: Comfortable (28px) — klik untuk Compact (24px)",
    lang_toggle_hover: "Bahasa: Indonesia — klik untuk English",

    new_connection_hover: "Koneksi baru",
    search_connections_hint: "Cari koneksi...",
    saved_connections: "Koneksi tersimpan",
    no_saved_connections: "Belum ada koneksi tersimpan.\nTambahkan koneksi baru di kanan.",
    no_matching_connections: "Tidak ada koneksi yang cocok.",
    conn_card_hover: "Double-click untuk hubungkan · Klik kanan untuk menu",
    import_from_url: "Import dari URL (opsional)",
    fill: "Isi",
    url_parsed_toast: "URL berhasil diparsing ke form!",
    url_invalid_toast: "Format URL harus postgres:// atau mysql://",
    database_engine: "Database Engine",
    name: "Nama",
    host: "Host",
    port: "Port",
    database: "Database",
    user: "User",
    password: "Password",
    password_keychain_hint: "Disimpan di Keychain",
    environment: "Lingkungan",
    env_prod_readonly: "production (read-only)",
    connecting: "Menghubungkan...",
    save_and_connect: "Simpan dan hubungkan",
    test_connection: "Tes koneksi",
    cancel_edit: "Batal Edit",

    data_grid: "‹ Data grid",
    sql_editor: "SQL editor",
    connections: "Koneksi",
    open_command_palette: "Buka Command Palette",
    keyboard_shortcuts: "Shortcut keyboard",
    loading_schema: "Memuat schema & tabel...",
    no_tables_found: "Tabel tidak ditemukan",
    no_tables_disconnected: "Belum ada tabel. Hubungkan ke database dulu.",
    tab_data: "Data",
    tab_structure: "Structure",
    add_row: "+ Baris",
    prev_page: "Halaman sebelumnya",
    next_page: "Halaman berikutnya",
    discard: "Batalkan",
    diff: "Diff",
    close_diff: "Tutup Diff",
    diff_preview_title: "Preview Diff Perubahan (1 Transaksi)",
    cell_inspector: "Cell Inspector",
    json_pretty_detected: "JSON terdeteksi (pretty-printed)",
    value_copied_toast: "Nilai disalin ke clipboard",
    update_sql_copied: "UPDATE SQL disalin",
    delete_sql_copied: "DELETE SQL disalin",
    inspector_empty: "Klik sel di tabel untuk melihat atau mengedit detailnya di sini.",
    filter_value_hint: "nilai...",
    filter_in_hint: "a, b, c...",
    raw_where_hint: "status = 'paid' AND total > 100",
    add_filter: "+ Filter",
    inspector: "Inspector",
    inspector_active: "● Inspector",
    inspector_hover: "Tampilkan/sembunyikan detail sel",
    columns: "Kolom",
    columns_active: "● Kolom",
    columns_hover: "Pilih kolom yang ditampilkan",
    columns_label: "Kolom:",
    export: "Export   ",
    export_hover: "Salin hasil ke CSV, JSON, atau SQL INSERT",
    copy_csv: "Copy CSV",
    copy_json: "Copy JSON",
    copy_sql_insert: "Copy SQL INSERT",
    undo_delete: "Batal Hapus",
    duplicate: "Duplikat",
    copied_one_row_json: "1 baris disalin sebagai JSON",
    search_page_hint: "Cari di halaman...",
    show_all: "Tampilkan semua",
    add_row_staging_title: "Tambah Baris Baru (staging)",
    add_to_staging: "Masukkan Staging",
    not_connected_title: "Belum terhubung ke database",
    not_connected_subtitle: "Pilih koneksi tersimpan atau buat koneksi PostgreSQL / MySQL baru.",
    connect_database: "Hubungkan database",
    copy_create_ddl: "Salin CREATE DDL",
    create_ddl_copied: "CREATE TABLE DDL disalin",
    col_column: "Kolom",
    col_data_type: "Tipe Data",
    col_key: "Key",
    col_numeric: "Numerik",
    no_open_table_title: "Tidak ada tabel terbuka",
    no_open_table_subtitle: "Pilih tabel dari sidebar kiri atau buka SQL Editor untuk menjalankan query.",
    refresh_table_hover: "Refresh tabel (Cmd+R)",

    running_ellipsis: "Menjalankan...",
    run_all: "Jalankan Semua",
    run_current_hover: "Jalankan teks terpilih atau statement di posisi cursor (Cmd+Enter)",
    run_all_hover: "Jalankan semua statement di tab ini berurutan dalam satu koneksi (Cmd+Shift+Enter)",
    explain: "Explain",
    explain_hover: "Jalankan EXPLAIN pada teks terpilih atau statement di cursor",
    filter_results_hint: "Filter hasil...",
    copy_error: "Salin Error",
    error_copied_toast: "Pesan error disalin",
    copy_stmt: "Salin Stmt",
    stmt_copied_toast: "Statement aktif disalin",
    format: "Format",
    sql_formatted_toast: "SQL diformat",
    duplicate_tab: "Duplikat Tab",
    clear_editor: "Kosongkan",
    saved_queries: "Tersimpan",
    bookmark_name_hint: "Nama bookmark...",
    history: "Riwayat",
    search_history_hint: "Cari riwayat...",
    no_history_yet: "Belum ada riwayat query.",
    no_matching_history: "Tidak ada riwayat cocok.",
    use_query: "Gunakan ›",
    snippet_label: "Snippet:",
    sql_editor_hint: "Tulis query SQL di sini... (Alt+Space / Ctrl+Space untuk autocomplete)",
    running_query: "Menjalankan query...",
    query_failed: "Query gagal",
    ready_to_run: "Siap menjalankan query",
    no_query_results_title: "Belum ada hasil query",
    no_query_results_subtitle: "Tulis SQL lalu tekan Jalankan untuk melihat hasilnya.",

    cat_action: "Aksi",
    cat_theme: "Tema",
    cat_help: "Bantuan",
    cat_table: "Tabel",
    cat_connection: "Koneksi",
    pal_open_grid: "Buka Data Grid",
    pal_open_sql: "Buka SQL Editor",
    pal_new_sql_tab: "Tab Query SQL baru",
    pal_disconnect: "Putus koneksi aktif",
    pal_manage_conn: "Kelola / Koneksi baru",
    pal_toggle_inspector: "Toggle Cell Inspector",
    pal_toggle_structure: "Toggle tampilan Data / Structure",
    pal_shortcuts: "Shortcut Keyboard",
    pal_search_hint: "Cari tabel, koneksi, atau perintah...",
    pal_no_results: "Tidak ada hasil cocok",
    pal_footer_hint: "↑↓ Navigasi  ·  Enter Pilih  ·  Esc Tutup",

    danger_title: "⚠ Konfirmasi Query Berbahaya",
    danger_run_anyway: "Tetap Jalankan",
    danger_drop: "Perintah DROP dapat menghapus objek database secara permanen.",
    danger_truncate: "Perintah TRUNCATE akan mengosongkan seluruh isi tabel.",
    danger_delete_all: "DELETE tanpa WHERE akan menghapus SEMUA baris di tabel.",
    danger_update_all: "UPDATE tanpa WHERE akan mengubah SEMUA baris di tabel.",
    unlock_title: "Unlock Write Production",
    unlock_desc: "Masukkan password koneksi yang tersimpan di Keychain untuk membuka akses write sementara pada sesi ini. Akan otomatis terkunci kembali saat disconnect.",
    unlock_hint: "Password koneksi (Keychain)",
    unlock_confirm: "Verifikasi & Buka",
    delete_conn_title: "Hapus Koneksi Tersimpan",
    pending_disconnect_title: "Putus Koneksi?",
    pending_switch_title: "Pindah Koneksi?",
    pending_disconnect_btn: "Putus & Buang",
    pending_switch_btn: "Pindah & Buang",

    sc_palette: "Buka Command Palette",
    sc_search_tables: "Cari tabel di sidebar",
    sc_sql_editor: "Buka SQL Editor",
    sc_connections: "Buka halaman Koneksi",
    sc_refresh: "Refresh tabel aktif",
    sc_commit: "Commit perubahan staging",
    sc_run_sql: "Jalankan query SQL",
    sc_cheatsheet: "Tampilkan cheat-sheet ini",
    sc_edit_cell: "Edit nilai sel inline",
    sc_copy_cell: "Salin nilai sel + toast",
    sc_privacy_mask: "Aktif/nonaktif masking privasi data",

    toast_privacy_mask_on: "Mode Privasi AKTIF — kolom sensitif disamarkan",
    toast_privacy_mask_off: "Mode Privasi NONAKTIF — nilai asli ditampilkan",
    toast_masked_edit_blocked: "Nonaktifkan Mode Privasi (Cmd+Shift+M) untuk edit kolom tersamar",
    pal_privacy_mask_on: "Aktifkan Masking Privasi",
    pal_privacy_mask_off: "Nonaktifkan Masking Privasi",
    masked_suffix: " (disamarkan)",

    toast_connect_first: "Hubungkan ke database terlebih dahulu",
    toast_connect_first_sql: "Hubungkan ke database terlebih dahulu untuk menjalankan SQL",
    toast_disconnected: "Koneksi diputus",
    toast_conn_deleted: "Koneksi tersimpan dihapus",
    toast_prod_locked: "Koneksi production dikunci kembali (read-only)",
    toast_prod_unlocked: "Akses write production dibuka sementara untuk sesi ini",
    toast_sql_empty: "Editor SQL masih kosong",
    toast_need_one_col: "Isi minimal 1 kolom untuk menambah baris",
    toast_row_staged: "Baris baru masuk ke staging",
    toast_tab_duplicated: "Tab SQL diduplikasi",
    toast_history_cleared: "Riwayat query dibersihkan",
    err_no_active_conn: "Tidak ada koneksi aktif.",
    err_port_invalid: "Port harus berupa angka 1–65535",
    new_conn_default_name: "koneksi_baru",
};

// Formatted string helpers for dynamic UI text.

pub fn edit_conn_title(kind: &str) -> String {
    match lang() {
        Language::En => format!("Edit {kind} connection"),
        Language::Id => format!("Edit koneksi {kind}"),
    }
}

pub fn new_conn_title(kind: &str) -> String {
    match lang() {
        Language::En => format!("New {kind} connection"),
        Language::Id => format!("Koneksi {kind} baru"),
    }
}

pub fn run_shortcut_label(shortcut: &str) -> String {
    match lang() {
        Language::En => format!("Run {shortcut}"),
        Language::Id => format!("Jalankan {shortcut}"),
    }
}

pub fn rows_count(n: usize) -> String {
    match lang() {
        Language::En => format!("{n} rows"),
        Language::Id => format!("{n} baris"),
    }
}

pub fn rows_count_i64(n: i64) -> String {
    match lang() {
        Language::En => format!("{n} rows"),
        Language::Id => format!("{n} baris"),
    }
}

pub fn rows_range(start: usize, end: usize, ms: u64, bytes: &str) -> String {
    match lang() {
        Language::En => format!("{start}–{end} rows · {ms} ms · {bytes}"),
        Language::Id => format!("{start}–{end} baris · {ms} ms · {bytes}"),
    }
}

pub fn rows_zero(ms: u64, bytes: &str) -> String {
    match lang() {
        Language::En => format!("0 rows · {ms} ms · {bytes}"),
        Language::Id => format!("0 baris · {ms} ms · {bytes}"),
    }
}

pub fn page_label(page: usize) -> String {
    match lang() {
        Language::En => format!("Page {page}"),
        Language::Id => format!("Hal {page}"),
    }
}

pub fn per_page_label(size: usize) -> String {
    match lang() {
        Language::En => format!("{size} / page"),
        Language::Id => format!("{size} / hal"),
    }
}

pub fn pending_changes_summary(total: usize, parts: &str) -> String {
    match lang() {
        Language::En => format!("{total} pending ({parts})"),
        Language::Id => format!("{total} perubahan ({parts})"),
    }
}

pub fn insert_cols_preview(n: usize) -> String {
    match lang() {
        Language::En => format!("+ INSERT ({n} cols)"),
        Language::Id => format!("+ INSERT ({n} kolom)"),
    }
}

pub fn deletes_count(n: usize) -> String {
    match lang() {
        Language::En => format!("{n} delete"),
        Language::Id => format!("{n} hapus"),
    }
}

pub fn staged_column_toast(col: &str) -> String {
    match lang() {
        Language::En => format!("Staged change to '{col}'"),
        Language::Id => format!("Perubahan '{col}' masuk staging"),
    }
}

pub fn copied_csv_toast(n: usize) -> String {
    match lang() {
        Language::En => format!("{n} rows copied as CSV"),
        Language::Id => format!("{n} baris disalin sebagai CSV"),
    }
}

pub fn copied_json_toast(n: usize) -> String {
    match lang() {
        Language::En => format!("{n} rows copied as JSON"),
        Language::Id => format!("{n} baris disalin sebagai JSON"),
    }
}

pub fn copied_sql_toast(n: usize) -> String {
    match lang() {
        Language::En => format!("{n} SQL INSERT statements copied"),
        Language::Id => format!("{n} INSERT SQL disalin"),
    }
}

pub fn copied_value_toast(preview: &str) -> String {
    match lang() {
        Language::En => format!("Copied: {preview}"),
        Language::Id => format!("Disalin: {preview}"),
    }
}

pub fn refreshing_table_toast(table: &str) -> String {
    match lang() {
        Language::En => format!("Refreshing '{table}'..."),
        Language::Id => format!("Merefresh '{table}'..."),
    }
}

pub fn structure_title(schema: &str, table: &str, cols: usize) -> String {
    match lang() {
        Language::En => format!("Table Structure: {schema}.{table} ({cols} columns)"),
        Language::Id => format!("Struktur Tabel: {schema}.{table} ({cols} kolom)"),
    }
}

pub fn search_table_hint(shortcut: &str) -> String {
    match lang() {
        Language::En => format!("Search tables ({shortcut})"),
        Language::Id => format!("Cari tabel ({shortcut})"),
    }
}

pub fn snippet_inserted_toast(lbl: &str) -> String {
    match lang() {
        Language::En => format!("Snippet {lbl} inserted"),
        Language::Id => format!("Snippet {lbl} dimasukkan"),
    }
}

pub fn results_rows(n: usize) -> String {
    match lang() {
        Language::En => format!("Results: {n} rows"),
        Language::Id => format!("Hasil: {n} baris"),
    }
}

pub fn switch_theme_label(next_theme: &str) -> String {
    match lang() {
        Language::En => format!("Switch theme to {next_theme}"),
        Language::Id => format!("Ganti tema ke {next_theme}"),
    }
}

pub fn theme_toast(theme_label: &str) -> String {
    match lang() {
        Language::En => format!("Theme: {theme_label}"),
        Language::Id => format!("Tema: {theme_label}"),
    }
}

pub fn refresh_table_pal_label(table: &str) -> String {
    match lang() {
        Language::En => format!("Refresh table '{table}'"),
        Language::Id => format!("Refresh tabel '{table}'"),
    }
}

pub fn testing_connection(kind: &str) -> String {
    match lang() {
        Language::En => format!("Testing {kind} connection..."),
        Language::Id => format!("Menguji koneksi {kind}..."),
    }
}

pub fn editing_conn_feedback(name: &str) -> String {
    match lang() {
        Language::En => format!("Editing '{name}' (leave password blank to keep current)"),
        Language::Id => format!("Mengedit '{name}' (kosongkan password jika tidak diubah)"),
    }
}

pub fn connecting_to(name: &str, kind: &str, host: &str, port: u16) -> String {
    match lang() {
        Language::En => format!("Connecting to {name} ({kind} · {host}:{port})..."),
        Language::Id => format!("Menghubungkan ke {name} ({kind} · {host}:{port})..."),
    }
}

pub fn connected_version(version: &str, ms: u64) -> String {
    match lang() {
        Language::En => format!("Connected to {version} ({ms} ms)"),
        Language::Id => format!("Terhubung ke {version} ({ms} ms)"),
    }
}

pub fn connected_env(name: &str, env: &str) -> String {
    match lang() {
        Language::En => format!("Connected to {name} ({env})"),
        Language::Id => format!("Terhubung ke {name} ({env})"),
    }
}

pub fn rows_updated_tx(n: u64) -> String {
    match lang() {
        Language::En => format!("{n} rows updated in 1 transaction"),
        Language::Id => format!("{n} baris diperbarui dalam 1 transaksi"),
    }
}

pub fn keychain_read_error(err: &str) -> String {
    match lang() {
        Language::En => format!("Failed to read Keychain: {err}"),
        Language::Id => format!("Gagal membaca Keychain: {err}"),
    }
}

pub fn saved_query_toast(name: &str) -> String {
    match lang() {
        Language::En => format!("Saved: '{name}'"),
        Language::Id => format!("Tersimpan: '{name}'"),
    }
}

pub fn delete_conn_message(name: &str) -> String {
    match lang() {
        Language::En => format!("Delete connection '{name}' and its password from Keychain?"),
        Language::Id => format!("Yakin ingin menghapus koneksi '{name}' beserta password di Keychain?"),
    }
}

pub fn pending_changes_nav_message(count: usize) -> String {
    match lang() {
        Language::En => format!("There are {count} uncommitted staged changes. Continuing will discard them."),
        Language::Id => format!("Ada {count} perubahan staging yang belum di-commit. Jika dilanjutkan, perubahan tersebut akan dibuang."),
    }
}

pub fn lang_switched_toast(next: Language) -> String {
    match next {
        Language::En => "Language: English".to_string(),
        Language::Id => "Bahasa: Bahasa Indonesia".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_toggle_and_defaults() {
        assert_eq!(Language::default(), Language::En);
        assert_eq!(Language::En.code(), "en");
        assert_eq!(Language::Id.code(), "id");
        assert_eq!(Language::En.toggle(), Language::Id);
        assert_eq!(Language::Id.toggle(), Language::En);
        assert!(!Language::En.is_rtl());
        assert!(!Language::Id.is_rtl());
    }

    #[test]
    fn language_serde_round_trip() {
        let en = serde_json::to_string(&Language::En).unwrap();
        let id = serde_json::to_string(&Language::Id).unwrap();
        assert_eq!(en, "\"en\"");
        assert_eq!(id, "\"id\"");
        assert_eq!(serde_json::from_str::<Language>(&en).unwrap(), Language::En);
        assert_eq!(serde_json::from_str::<Language>(&id).unwrap(), Language::Id);
    }
}
