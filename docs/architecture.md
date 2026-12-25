# Architecture Guide

**DB Client** is a single-binary native desktop app built with `eframe`/`egui` for rendering and `tokio` + `sqlx` for asynchronous PostgreSQL and MySQL I/O.

## High-Level Data Flow

```mermaid
flowchart LR
    UI["egui Screens\n(Connections / DataGrid / SqlEditor)"] -->|user actions| App["DbClientApp\n(src/app.rs)"]
    App -->|spawn async task| Tokio["tokio Runtime"]
    Tokio --> Driver["ActiveDriver\n(PostgresDriver / MysqlDriver)"]
    Driver --> DB[("PostgreSQL / MySQL")]
    Driver -->|AsyncEvent via mpsc| App
    App -->|request_repaint| UI
    App --> Store["store.rs\n(JSON metadata, history, bookmarks)"]
    App --> Keychain["keychain.rs\n(OS Keychain passwords)"]
```

## Screen & Session Model

The app uses a **connection-scoped workspace** model:

- **`Screen::Connections`** is the launch screen. Users can create, edit, test, delete, and connect to saved databases.
- **`Screen::DataGrid`** and **`Screen::SqlEditor`** are gated behind `is_live_connection == true`.
- When switching between connections or disconnecting, `DbClientApp` snapshots the current `ConnectionSession` (`sql_tabs`, `active_sql_tab_id`, `next_sql_tab_id`, `filters_by_table`) into `sessions_by_conn` in memory.
- If staged edits/inserts/deletes exist (`total_pending_all() > 0`), a confirmation modal prevents accidental loss before switching or disconnecting.

## Module Breakdown

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` / `src/lib.rs` | Application entry point and library exports for unit tests. |
| `src/app.rs` | Central state (`DbClientApp`), `ActiveDriver` enum, async `mpsc` bridge, session isolation, staging/commit logic, global keyboard shortcuts. |
| `src/driver.rs` | Unified `DbDriver` trait, core DTOs (`ConnectionConfig`, `TableInfo`, `ColumnInfo`, `RowChange`, `TablePageRequest`), and identifier quoting helpers. |
| `src/postgres.rs` | PostgreSQL driver (`sqlx::PgPool`), schema/column introspection, read-only production guard, transactional `apply_changes`. |
| `src/mysql.rs` | MySQL driver (`sqlx::MySqlPool`), schema/column introspection, read-only production guard, transactional `apply_changes`. |
| `src/query_builder.rs` | Safe, parameterized SQL builders for paging, filtering, sorting, and `UPDATE` / `INSERT` / `DELETE` statements. |
| `src/decode.rs` | Type-safe row decoding (`NULL`, numbers, UUID, `timestamptz`, JSON/JSONB, arrays, enums) into display-ready strings/JSON. |
| `src/keychain.rs` | Platform-native OS credential store wrapper (`keyring-core`). |
| `src/store.rs` | JSON persistence for connection metadata (no passwords), query history, and saved query bookmarks. |
| `src/theme.rs` | Color palettes (`NeoBrutal` and `Clean`), bundled fonts, and reusable styled widgets. |
| `src/ui/connections.rs` | Saved connections sidebar, URL parser import, connection form, test/connect feedback. |
| `src/ui/data_grid.rs` | Table tabs, filter chips, pagination footer, pending diff drawer, Cell Inspector panel, Structure view, virtualized grid. |
| `src/ui/sql_editor.rs` | Multi-tab SQL editor, syntax highlighter, snippets, saved queries, query history sidebar, results grid. |
| `src/ui/palette.rs` | Animated `Cmd+K` Command Palette with connection-aware action filtering. |
| `src/ui/fx.rs` | Micro-animations, toast notifications, destructive SQL guard, confirmation/shortcuts modals, CSV/JSON/SQL formatters, DDL generator. |
| `scripts/package-macos.sh` | Release build script producing an ad-hoc signed `DB Client.app` with generated `AppIcon.icns`. |

## Local Persistence

Connection metadata, query history, and bookmarks are stored in the OS app data directory resolved by `directories::ProjectDirs::from("com", "yayanbachtiar", "db-client")`:

- **macOS:** `~/Library/Application Support/com.yayanbachtiar.db-client/`
- **Linux:** `~/.local/share/db-client/`
- **Windows:** `%APPDATA%\yayanbachtiar\db-client\data\`

Files:
- `connections.json` — connection metadata only (**never** passwords)
- `history.json` — deduplicated query history (capped at 25 entries)
- `saved_queries.json` — named SQL bookmarks

Passwords are stored separately in the OS keychain under service name `com.yayanbachtiar.db-client`, keyed by `connection.id`.

## Safety Guarantees

1. **Identifier quoting:** `quote_ident_for(kind, ident)` uses double quotes for PostgreSQL and backticks for MySQL.
2. **Parameterized values:** Filter values, `LIMIT`/`OFFSET`, and row mutations are always sent as bound parameters.
3. **Production read-only enforcement:** Connections with `Environment::Production` execute read-only session statements and disable grid editing.
4. **Atomic staging commits:** Multiple cell edits, inserts, and deletes on the active table are committed together in a single transaction, and rolled back on error while keeping staged edits intact for review.
5. **Comment-aware destructive SQL guard:** Strips `--` and `/* ... */` comments before inspecting each `;`-separated statement for `DROP`, `TRUNCATE`, or `DELETE`/`UPDATE` lacking `WHERE`.
