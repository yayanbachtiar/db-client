# Changelog

All notable changes to **DB Client** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.5] - 2026-12-31

### Added
- **SQLite driver support** (`src/sqlite.rs`) with `sqlx` SQLite feature enabled.
- **Privacy Mode / PII Data Masking** (`src/masking.rs`) for client-side display and safe exports (`Partial`, `Redact`, `Hash`, `NULL`).
- **Dialect-aware SQL script splitter** (`src/sql_script.rs`) supporting strings, quoted identifiers, comments, and PostgreSQL dollar-quoted strings.
- **Brand assets** (`assets/brand/latch-*.svg`) for the Latch rebrand.
- **GitHub community standards**: `CODE_OF_CONDUCT.md`, `SECURITY.md`, `SUPPORT.md`, issue templates (`.github/ISSUE_TEMPLATE/`), and `.github/PULL_REQUEST_TEMPLATE.md`.

### Changed
- Rebranded application bundle, DMG packaging, README, and release workflow from **DB Client** to **Latch**.
- Updated UI, drivers (`postgres`, `mysql`), query builder, autocomplete, i18n, and persistence store.

## [0.1.4] - 2026-12-26

### Added
- **Unified macOS titlebar** (`fullsize content view`) with integrated window traffic lights, sidebar toggle, search button (`Cmd+K`), `connection / table` breadcrumb, window dragging, and minimal actions (`SQL Editor` / `Data Grid`, `Inspect`, `Settings`).
- **Settings dialog (`Cmd+,`)** consolidating `Theme` (`Clean Light`, `Neo-Brutalism`, `Glass Light`, `Glass Dark`), `Density` (`Compact` / `Comfortable`), and `Language` (`EN` / `ID`) in one place.

### Changed
- **UX deduplication**: removed duplicate `Settings`, `Inspector`, `SQL Editor`, `Connections`, `Cmd+K`, theme, density, and language buttons from inner toolbars and sidebars.
- **Crisp Glass themes**: made `Glass Light` and `Glass Dark` fully solid and sharp by default (removed full-window OpenGL transparency blur that washed out text and data rows).

## [0.1.3] - 2026-12-26

### Added
- **Multi-language UI (EN / ID)** (`src/i18n.rs`) with persisted language toggle in the header and Connections sidebar.
- **Liquid Glass themes (`Glass Light` & `Glass Dark`)** in `src/theme.rs` with frosted translucent surfaces, rounded corners, specular hairline borders, and dark-mode SQL syntax highlighting.
- **Native macOS Vibrancy** (`src/macos_vibrancy.rs`) using GPU-composited `NSVisualEffectView` (`UnderWindowBackground` / `BehindWindow`) behind a transparent `eframe` surface with automatic Aqua/DarkAqua appearance switching.
- **TablePlus-style Multiple Open Connections**: concurrent `live_drivers`, isolated per-connection session state (tables, open tabs, filters, sorting, SQL tabs, staged edits), instant switching without reconnect, per-tab close (`×`), and a top connection tab strip with `+`.
- **Copy Markdown** export (GFM table) in Data Grid Export menu and SQL Editor results toolbar (`MD`).
- **Pin / Favorite Tables** persisted per connection (`pinned_tables.json`) with a `★ Pinned` section at the top of the sidebar and right-click Pin/Unpin context menu.

### Fixed
- **Reduced idle CPU usage**: removed continuous `request_repaint_after` loops in `fx::pulsing_dot` and `fx::animated_empty_hero` so the app stays quiet when idle.

## [0.1.2] - 2026-12-25

### Added
- **Context-aware SQL Autocomplete** (`src/autocomplete.rs`) with floating TablePlus/VSCode-style dropdown in the SQL Editor:
  - Scans the entire query (`FROM`, `JOIN`, `UPDATE`, `INTO`), including clauses **after** the cursor (e.g. `SELECT id, name, pho FROM user LIMIT 50`).
  - Supports table aliases and dot-triggers (`u.`).
  - Automatically and lazily fetches column metadata (`ActiveDriver::list_columns`) for referenced tables not yet opened in the Data Grid.
  - Case-insensitive table/column cache lookup (including `schema.table` keys) with prefix matches ranked ahead of substring matches.
  - Multiple manual trigger shortcuts: **`Alt+Space`**, **`Ctrl+Space`**, and **`Esc`** toggle (TablePlus convention), with `↑`/`↓`, `Tab`/`Enter` to accept, and `Esc` to dismiss.
- **Query Telemetry & Production Write Unlock** (`src/telemetry.rs`):
  - Execution log drawer ("Show Query") with timestamp, duration, row count, payload size estimate, and error indicator.
  - Session-scoped temporary write unlock (`set_write_unlocked`) for `production` connections.
- **TablePlus-inspired Connections sidebar** with search filter, scannable layout, and isolated action buttons.

### Fixed
- **MySQL & PostgreSQL decoding** (`src/decode.rs`): added `BigDecimal` support (`DECIMAL`/`NEWDECIMAL`/`NUMERIC`), MySQL `YEAR`, `BIT`, `BINARY`/`VARBINARY`/`BLOB`/`GEOMETRY`, and PostgreSQL `OID` decoding.

## [0.1.1] - 2026-12-25

### Changed
- Unified UI sizing, added density mode, DMG packaging script (`scripts/build-dmg.sh`), and macOS GitHub Actions release workflow (`.github/workflows/release.yml` on `macos-latest`).

## [0.1.0] - 2026-12-25

### Added
- Native desktop client built with Rust, `egui` 0.38, `eframe`, `tokio`, and `sqlx` 0.9.
- **PostgreSQL & MySQL** driver support with TLS (`rustls-ring-native-roots`).
- **Connection Manager** with URL import (`postgres://` / `mysql://`), connection testing with server version & latency, edit/cancel-edit flow, delete confirmation modal, and environment badges (`local`, `staging`, `production (read-only)`).
- **OS Keychain integration** via `keyring-core` (macOS Keychain, Linux Secret Service, Windows Credential Manager); deleting a saved connection also removes its stored credential.
- **Connection-scoped workspace:** app launches on Connections, `DataGrid` and `SQL Editor` require an active live connection, and `Disconnect` + uncommitted-change confirmation modals protect staged edits.
- **Per-connection session isolation:** SQL tabs and table filters are preserved separately per connection.
- **Data Grid** with virtualized table rendering, server-side filters and sorting, accurate `LIMIT page_size + 1` pagination (`25 / 50 / 100`), in-page quick search, column visibility picker, table tabs with close button, and empty state CTA when no tables are open.
- **Staging & Atomic Commit workflow:** inline cell editing, insert row, duplicate row, delete row, expandable Diff drawer, and single-transaction commit (`Cmd+S`).
- **Structure View** with column metadata (`PK`, type, numeric flag) and `CREATE TABLE` DDL copy.
- **Cell Inspector panel** with pretty-printed JSON viewer, multi-line editor, column quick stats (`min`, `max`, `avg`, `sum`, `null`), and copy `UPDATE` / `DELETE` SQL actions.
- **Export utilities:** copy grid or query results as CSV, JSON, or SQL `INSERT` statements.
- **Multi-tab SQL Editor** with syntax highlighting, SQL formatter, tab duplication, quick dialect-aware snippets, persistent query history (max 25), and persistent saved query bookmarks.
- **Destructive SQL safety guard:** strips `--` and `/* ... */` comments and checks each semicolon-separated statement for `DROP`, `TRUNCATE`, and `DELETE` / `UPDATE` without `WHERE`.
- **Command Palette (`Cmd+K`)** with connection-aware actions and **Shortcuts Cheat-Sheet (`Cmd+/`)**.
- **Themes:** Neo-Brutalism and Clean Light mode toggle with micro-animations and floating toast notifications.
- **macOS packaging script** (`scripts/package-macos.sh`) generating `AppIcon.icns`, `Info.plist`, and an ad-hoc signed `DB Client.app`.

### Fixed
- Removed misleading fallback to the first saved connection when disconnected.
- Prevented opening SQL Editor outside an active database connection.
- Fixed pagination next-page detection when row count exactly equals page size.
- Fixed destructive SQL guard bypass when queries begin with SQL comments.
