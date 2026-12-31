# Architecture Guide

**Latch** is a single-binary native desktop database client built with `eframe`/`egui` for rendering and `tokio` + `sqlx` for asynchronous **PostgreSQL**, **MySQL**, and **SQLite** I/O.

## High-Level Data Flow

```mermaid
flowchart LR
    UI["egui Screens\n(Connections / DataGrid / SqlEditor)"] -->|user actions| App["DbClientApp\n(src/app.rs)"]
    App -->|spawn async task| Tokio["tokio Runtime"]
    Tokio --> Driver["ActiveDriver\n(Postgres / Mysql / Sqlite)"]
    Driver --> DB[("PostgreSQL / MySQL / SQLite")]
    Driver -->|AsyncEvent via mpsc| App
    App -->|request_repaint| UI
    App --> Store["store.rs\n(atomic JSON persistence)"]
    App --> Keychain["keychain.rs\n(OS Keychain passwords)"]
```

## Screen & Session Model

The app uses a **connection-scoped, multi-tab workspace** model:

- **`Screen::Connections`** is the launch screen. Connections are grouped by environment (`PRODUCTION`, `STAGING`, `LOCAL`), with URL import, DataGrip/DBeaver import, SSL Mode + CA cert configuration, and a native SQLite **Open File…** picker.
- **`Screen::DataGrid`** and **`Screen::SqlEditor`** are gated behind `is_live_connection == true`.
- Multiple live connections stay open concurrently (`live_drivers`), with isolated per-connection state (`ConnectionSession`: SQL tabs, open table tabs, filters, raw `WHERE`, `hidden_columns_by_table`, `structure_cache`, staged edits, privacy mask toggle, and production write-unlock state).
- Switching connections or disconnecting with staged edits (`total_pending_all() > 0`) triggers a confirmation modal before anything is discarded.

## Module Breakdown

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` / `src/lib.rs` | Application entry point (`--demo` flag) and library exports for unit tests. |
| `src/app.rs` | Central state (`DbClientApp`), `ActiveDriver` enum, async `mpsc` bridge, query cancellation (`AbortHandle`), session isolation, staging/commit logic, global keyboard shortcuts. |
| `src/driver.rs` | `DbDriver` trait, core DTOs (`ConnectionConfig`, `SslMode`, `TableInfo`, enriched `ColumnInfo`, `TableStructure`, `IndexInfo`, `ForeignKeyInfo`, `ProcessInfo`, `RowChange`, `TablePageRequest`), identifier quoting, `is_boolean_type`, and index DDL builders. |
| `src/postgres.rs` | PostgreSQL driver (`sqlx::PgPool`), SSL/CA options, enriched `list_columns`/`describe_table`, `pg_stat_activity` process list + cancel/terminate, transactional `apply_changes`. |
| `src/mysql.rs` | MySQL driver (`sqlx::MySqlPool`), SSL/CA options, enriched `list_columns`/`describe_table`, `parse_mysql_enum_values`, `PROCESSLIST` + `KILL`/`KILL QUERY`, transactional `apply_changes`. |
| `src/sqlite.rs` | SQLite driver (`sqlx::SqlitePool`), fast `list_tables`, read-only `PRAGMA query_only = ON` + allowlist, `describe_table` (`PRAGMA` + `sqlite_master`), `expects_single_row` rollback guard, in-memory unit tests. |
| `src/query_builder.rs` | Safe, typed, index-friendly parameterized SQL builders for paging, filters (`=`, `!=`, `>`, `<`, `>=`, `<=`, `ILIKE`, `IS NULL`, `IS NOT NULL`, `IN`), raw `WHERE` validation, and row mutations. |
| `src/sql_script.rs` | Dialect-aware SQL statement splitter handling strings, comments, quoted identifiers, and PostgreSQL dollar-quoted blocks (`$tag$...$tag$`). |
| `src/sql_lint.rs` | Pure local pre-run SQL diagnostics (unclosed strings/comments/parens, trailing comma, missing `WHERE`, destructive DDL, production `SELECT` without `LIMIT`). |
| `src/global_search.rs` | Pure, bounded cross-table search SQL builder (`Exact` / `Contains`) across PostgreSQL, MySQL, and SQLite. |
| `src/autocomplete.rs` | Context-aware SQL autocomplete (`FROM`/`JOIN`/`UPDATE` scanning, alias dot-triggers, lazy column fetch). |
| `src/masking.rs` | Client-side PII masking engine (`Partial`, `Redact`, `HashPreview`, `Null`) with wildcard rules and UTF-8 safety. |
| `src/import.rs` | Password-free local connection importer for DataGrip (`dataSources.xml`) and DBeaver (`data-sources.json`). |
| `src/decode.rs` | Type-safe row decoding (`NULL`, `BigDecimal`, UUID, `timestamptz`, JSON/JSONB, arrays, enums, MySQL binary/bit/year, PG OID). |
| `src/telemetry.rs` | Query execution telemetry log, payload byte estimator, and session-scoped production write-unlock verification. |
| `src/keychain.rs` | Platform-native OS credential store wrapper (`keyring-core`). |
| `src/store.rs` | Atomic temp-file+rename JSON persistence for connections, settings, history, bookmarks, pinned tables, workspaces, and saved table views. |
| `src/i18n.rs` | EN / ID UI localization. |
| `src/theme.rs` | Four built-in themes (`Clean Light`, `Neo-Brutalism`, `Glass Light`, `Glass Dark`), density modes, bundled fonts, and styled widgets. |
| `src/macos_vibrancy.rs` | Native macOS `NSVisualEffectView` vibrancy integration. |
| `src/mock.rs` | Filter/edit DTOs and `--demo` sample dataset. |
| `src/ui/connections.rs` | Environment-grouped connections sidebar, URL import, DataGrip/DBeaver importer, SQLite `Open File…` picker, SSL Mode & CA cert form. |
| `src/ui/data_grid.rs` | Virtualized grid, right-click context menu, typed filter chips, staging diff drawer, **Whole-Row Inspector** (all fields + field search + type-aware editors), and **Rich Structure View** (`Columns`, `Indexes` with Add/Drop, `Foreign Keys` with `↗` jump, quoted `DDL`). |
| `src/ui/sql_editor.rs` | Multi-tab renameable SQL editor, collapsible **Schema Explorer** sidebar, `Cmd+F` Find & Replace, live lint badge, `Cancel` button, result history/pinning, Right/Bottom results dock, and syntax highlighting. |
| `src/ui/palette.rs` | `Cmd+K` / `Cmd+P` Command Palette with connection-aware action filtering and Process List launcher. |
| `src/ui/fx.rs` | Unified macOS titlebar, Settings modal (`Cmd+,`), **Process List / Terminate** modal, destructive SQL guard modal (with production acknowledgment), shortcuts modal, toast notifications, dialect-accurate DDL generator, and CSV/JSON/Markdown/SQL exporters. |
| `scripts/bench.sh` / `benches/core_bench.rs` | Reproducible release binary size, runtime RSS/CPU, and zero-dependency core micro-benchmarks. |
| `scripts/package-macos.sh` / `scripts/build-dmg.sh` | macOS `.app` and `.dmg` release packaging scripts. |

## Local Persistence

Metadata is stored in the OS app data directory resolved by `directories::ProjectDirs::from("com", "yayanbachtiar", "latch")`:

- **macOS:** `~/Library/Application Support/com.yayanbachtiar.latch/`
- **Linux:** `~/.local/share/latch/`
- **Windows:** `%APPDATA%\yayanbachtiar\latch\data\`

Files (written atomically where mutated):
- `connections.json` — connection metadata only (**never** passwords)
- `settings.json` — theme, density, language, and PII masking preferences
- `workspaces.json` — crash-safe per-connection SQL tabs and open table tabs (no result rows or passwords)
- `saved_views.json` — named table view presets
- `pinned_tables.json` — per-connection favorite tables
- `history.json` — deduplicated query history (capped at 25 entries)
- `saved_queries.json` — named SQL bookmarks

Passwords are stored exclusively in the OS keychain under service name `com.yayanbachtiar.latch`, keyed by `connection.id`.

## Safety Guarantees

1. **Identifier quoting:** `quote_ident_for(kind, ident)` uses double quotes for PostgreSQL/SQLite and backticks for MySQL.
2. **Parameterized values:** Table paging, typed filters, and row mutations use bound parameters (`sqlx`).
3. **Production read-only enforcement:** `Environment::Production` sets read-only sessions (`default_transaction_read_only = on` on PG, `SET SESSION TRANSACTION READ ONLY` on MySQL, `PRAGMA query_only = ON` + PRAGMA allowlist on SQLite) and blocks grid/index writes unless explicitly unlocked.
4. **Atomic staging commits:** Multiple staged edits, inserts, and deletes commit together in one transaction with `expects_single_row` rollback protection across all three engines.
5. **Comment-aware destructive SQL guard + pre-run lint:** Strips `--` / `/* ... */` comments before inspecting each `;`-separated statement, requires confirmation (plus explicit production acknowledgment checkbox), and flags issues live via `src/sql_lint.rs`.
6. **Privacy Masking:** Keeps raw rows unmutated in memory, masks display and exports when enabled, and blocks editing masked columns.
