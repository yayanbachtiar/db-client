# Changelog

All notable changes to **DB Client** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-31

### Added
- **SSL Mode & CA Cert Support** (`329a9a6`): `disable`, `prefer`, `require`, `verify-ca`, and `verify-full` with optional custom CA certificate path for PostgreSQL and MySQL.
- **SQLite Native File Picker (`Open File…`)**: clean SQLite connection form with path input, non-blocking OS file dialog, and automatic connection-name fill from file stem.
- **Rich Table Structure Introspection**: 4 sub-tabs in Structure view (**Columns**, **Indexes**, **Foreign Keys** with clickable `↗` jump, and dialect-accurate quoted **DDL** with `Copy DDL` and `Open in SQL Editor`).
- **Index Management DDL (`+ Add Index` / `Drop Index`)**: create and drop indexes directly from **Structure → Indexes** with live SQL preview, `UNIQUE` toggle, and inline confirmation before dropping.
- **Whole-Row Inspector & Type-Aware Editors**: inspect all fields of a selected row with **`Search field...`**, batch **`Apply (N)`**, boolean toggle pills, `ENUM` dropdown pickers, live JSON validation + `Pretty`, and **`Set NULL` / `Use Default`** chips.
- **Process List & Terminate**: monitor active sessions (`pg_stat_activity` / `information_schema.PROCESSLIST` / SQLite PRAGMAs) from `Cmd+K` with filter, **Cancel Query**, and guarded **Terminate** actions.
- **Global Cross-Table Data Search (`Cmd+Shift+F`)**: search values across all tables (`Exact` / `Contains`) with streaming results, **Stop** button, Privacy Mask support, and click-to-jump.
- **SQL Editor Upgrades**: collapsible **Schema Explorer** sidebar (lazy column fetch + click-to-insert), inline **`Cmd+F` Find & Replace All**, pre-run SQL lint diagnostics (`src/sql_lint.rs`), **`Cancel`** running query (`AbortHandle`), result history, pinned results, and Right/Bottom dock toggle.
- **Saved Table Views (`saved_views.json`)**: save and apply `raw_where`, sort, `hidden_columns`, and `page_size` presets per table via the **`Views`** dropdown, plus persistent `hidden_columns_by_table` when switching tables.
- **Data Grid Context Menu**: right-click cell menu with `Copy Cell`, `Inspect Row`, `Filter = / != / IS NULL`, `Set NULL`, `Revert Cell`, and `Delete / Restore Row`.
- **Connection Manager Polish**: environment grouping (`PRODUCTION` with `RO` badge, `STAGING`, `LOCAL`) and password-free **DataGrip XML / DBeaver JSON importer** (`src/import.rs`).
- **`--demo` Mode**: launch `Latch --demo` with safe sample data for demos and screenshots.
- **Benchmarks & Coverage CI**: zero-dependency `benches/core_bench.rs`, reproducible `scripts/bench.sh`, and `.github/workflows/coverage.yml` (`cargo-llvm-cov` on core/safety modules).

### Changed
- Migrated repository, crate, bundle, and OS storage/keychain identifiers from `db-client` to `latch` (`com.yayanbachtiar.latch`, `8ddc94f`).
- `Cmd+P` now opens the Command Palette fuzzy switcher when connected.
- Synced `README.md` and `docs/architecture.md` with current modules, `84` unit tests, Apple M1 benchmarks, and `--demo` screenshot instructions.

### Fixed
- **SQLite:** removed O(N) `SELECT COUNT(*)` scan on connect in `list_tables()`, fixed `TABLES`/`VERSION` snippets to emit native SQLite SQL, added `expects_single_row` rollback guard in `apply_changes()`, and enforced `PRAGMA query_only = ON` plus a read-only `PRAGMA` allowlist.
- **Idle CPU:** replaced continuous sine-wave pending-cell animation in Data Grid with a static amber highlight and left accent notch.
- **Atomic Persistence:** switched `pinned_tables.json`, `history.json`, and `saved_queries.json` to atomic temp-file+rename writes.

### Security
- Destructive SQL confirmation modal on `production` connections now requires an explicit acknowledgment checkbox before execution.
- Global `LIKE` scan on `production` connections requires explicit acknowledgment and masks result previews when Privacy Mode is active.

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
