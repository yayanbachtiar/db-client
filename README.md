# Latch

*Query fast. Commit safely.*

A fast, native desktop database client for **PostgreSQL**, **MySQL**, and **SQLite**, built with **Rust**, **egui**, and **sqlx**.

No Electron. No background daemons. Passwords stay in your OS keychain, data edits are staged before commit, and destructive SQL requires explicit confirmation.

![Version](https://img.shields.io/badge/version-0.2.0-blue)
![Rust](https://img.shields.io/badge/rust-2024%20edition-orange)
![Databases](https://img.shields.io/badge/db-PostgreSQL%20%7C%20MySQL%20%7C%20SQLite-2563eb)
![License](https://img.shields.io/badge/license-MIT-green)

---

## Key Features

### Connection-Scoped Workspace
- **Connections-first launch:** Starts on the Connection Manager so Data Grid and SQL Editor are always bound to an active database connection, grouped by environment (`PRODUCTION` with `RO` badge, `STAGING`, `LOCAL`).
- **PostgreSQL, MySQL & SQLite:** Full support including **SQLite Open File…** native picker (`:memory:` or local `.db`/`.sqlite`), **SSL Mode** (`disable` → `verify-full`) with optional CA cert, and **DataGrip XML / DBeaver JSON importer** (passwords never imported).
- **Per-connection session isolation:** SQL tabs, open tables, and filters are scoped per connection and persisted crash-safely (`workspaces.json`).
- **Explicit disconnect & uncommitted guards:** Switching connections or disconnecting with staged edits triggers a confirmation modal before anything is discarded.
- **URL quick-import:** Paste a `postgres://` or `mysql://` connection string to populate the form automatically.
- **Environment tags:** Mark connections as `local`, `staging`, or `production (read-only)`. Production connections enforce read-only sessions and block grid writes.
- **Client-side PII Data Masking (`Cmd+Shift+M`):** Mask emails, phones, tokens, and secrets across grid, SQL results, Row Inspector, and clipboard exports without mutating DB data.

### Data Grid, Structure & Staging Workflow
- **Virtualized table grid:** Smooth horizontal and vertical scrolling powered by `egui_extras::TableBuilder`.
- **TablePlus-style staging:** Double-click any cell (or use **+ Row**, **Duplicate**, or **Delete Row**) to stage changes locally. Inspect the generated **Diff** drawer before committing everything in **one atomic transaction** (`Cmd+S`).
- **Accurate pagination:** Fetches `page_size + 1` rows so the Next page button never leads to an empty page. Supports `25 / 50 / 100` rows per page.
- **Typed, index-friendly server filtering & sorting:** Add typed filter chips (`=`, `!=`, `>`, `<`, `>=`, `<=`, `ILIKE`, `IS NULL`, `IS NOT NULL`, `IN`), optional raw `WHERE`, and click column headers to sort.
- **Whole-Row Inspector panel:** Inspect **all fields** of the selected row with a **`Search field...`** filter, per-field copy, multi-field batch **Apply (N)**, **Copy Row JSON**, and **DELETE SQL**.
- **Rich Structure view & Index DDL:** Explore **Columns** (type, `Null`, `Default`, composite `PK #`, `FK`, comments), **Indexes** (**`+ Add Index`** / **`Drop Index`** with live SQL preview), **Foreign Keys** (clickable `↗` jump), and dialect-accurate quoted **DDL** (`Copy DDL` / `Open in SQL Editor`).
- **Process List & Terminate:** Inspect active sessions (`pg_stat_activity` / `information_schema.PROCESSLIST` / SQLite PRAGMAs) from `Cmd+K`, with **Cancel** and guarded **Terminate** actions.
- **One-click exports:** Copy grid or query results as **CSV**, **JSON**, **Markdown**, or SQL **`INSERT`** statements.

### SQL Editor & Safety Guards
- **Multi-tab, renameable SQL editor** with syntax highlighting, autocomplete, SQL formatter, dialect-aware script splitter (`Cmd+Enter` run selection/statement, `Cmd+Shift+Enter` run all), result history/pinning, and Right/Bottom results dock toggle.
- **Destructive SQL guard:** Intercepts `DROP TABLE/DATABASE/SCHEMA`, `TRUNCATE`, and `DELETE` / `UPDATE` statements missing a `WHERE` clause — even after `--` line or `/* ... */` block comments or in multi-statement batches — with an explicit acknowledgment checkbox on production.
- **Persistent history & saved queries:** Deduplicated query history (newest 25) and named query bookmarks stored locally in your app data directory.

### Themes & Navigation
- **Four built-in themes:** Toggle between **Clean Light**, **Neo-Brutalism**, **Glass Light**, and **Glass Dark** (with native macOS vibrancy and EN/ID localization).
- **Command Palette (`Cmd+K`):** Jump to tables, switch connections, open **Process List**, toggle Privacy Mask/panels/themes, or run workspace actions from the keyboard.
- **Built-in shortcuts cheat-sheet (`Cmd+/`):** Always one keypress away.

---

## Screenshots & Demo Mode

Launch **Latch** with safe sample data (no live database or credentials needed) to capture clean screenshots for **LinkedIn**, **Threads**, or docs:

```bash
cargo run --release -- --demo
```

Recommended shots for sharing:
1. **Connections Manager** — grouped `PRODUCTION` / `STAGING` / `LOCAL` + SQLite `Open File…`
2. **Data Grid + Whole-Row Inspector** — toggle `Cmd+Shift+M` (Privacy Mask) for a clean security shot
3. **Structure → Indexes / DDL** — showing composite PK, FKs, and `+ Add Index` SQL preview
4. **SQL Editor** — docked results with pinned snapshot + `Cmd+K` Command Palette

*(Drop captured PNGs into `docs/screenshots/` and embed them here.)*

---

## Benchmarks & Quality

Measured on **Apple M1 · Darwin arm64 · `rustc 1.99.0` (release, thin LTO, stripped)**:

| Metric | Value |
| :--- | ---: |
| Release binary size (`target/release/latch`) | **13.84 MB** (`14,510,304` bytes) |
| Unit tests (`cargo test`) | **84 passing** |
| Core coverage CI | `.github/workflows/coverage.yml` (`cargo-llvm-cov`, core/safety modules) |

### Core Micro-Benchmarks (`cargo bench --bench core_bench`)

| Benchmark | Iterations | Median | p95 | Throughput |
| :--- | ---: | ---: | ---: | ---: |
| `sql_script::split_statements (26 stmts)` | 2000 | 25.62 µs | 39.33 µs | 35,708 ops/s |
| `masking::match_and_mask (6 cols)` | 5000 | 5.50 µs | 6.50 µs | 173,772 ops/s |
| `masking::hash_preview (email)` | 10000 | 0.08 µs | 0.08 µs | 9,512,865 ops/s |
| `query_builder::build_table_page_sql (PG)` | 5000 | 1.88 µs | 2.00 µs | 517,288 ops/s |
| `autocomplete::suggest (alias dot)` | 3000 | 1.42 µs | 1.46 µs | 699,600 ops/s |

Reproduce anytime (add `--with-runtime` to also sample live idle RSS & CPU using `--demo`):

```bash
bash scripts/bench.sh --with-runtime
```

---

## Installation

### Option 1: macOS Release Bundle
1. Download `Latch.app` (or the release archive) from the [GitHub Releases](https://github.com/yayanbachtiar/latch/releases) page.
2. Move `Latch.app` into `/Applications`.
3. Because release builds are ad-hoc signed, if macOS Gatekeeper warns on first launch, right-click the app and choose **Open** (or run `xattr -dr com.apple.quarantine "/Applications/Latch.app"`).

### Option 2: Build from Source

**Prerequisites**
- Rust toolchain supporting **Edition 2024** (`rustup update stable`)
- On macOS: Xcode Command Line Tools (`xcode-select --install`)
- On Linux: standard GUI/TLS development packages (`libxkbcommon-dev`, `libwayland-dev`, `libssl-dev`, `pkg-config`)

```bash
git clone https://github.com/yayanbachtiar/latch.git
cd latch

# Run unit tests
cargo test

# Run in release mode
cargo run --release
```

### Packaging the macOS `.app` Bundle

```bash
bash scripts/package-macos.sh
# Output: target/release/Latch.app

# Install into /Applications
rm -rf "/Applications/Latch.app"
ditto "target/release/Latch.app" "/Applications/Latch.app"
```

The script compiles the release binary, generates `AppIcon.icns`, writes `Info.plist`, and ad-hoc signs the bundle.

---

## Quick Start

1. Launch **Latch** — you will land on the **Connections** screen.
2. Either paste a `postgres://` / `mysql://` URL and click **Isi**, or fill in host, port, database, user, password, and environment (`local` / `staging` / `production`).
3. Click **Tes koneksi** to verify server version and latency, then **Simpan dan hubungkan**.
4. Browse tables from the left sidebar, double-click cells to stage edits, press **`Cmd+S`** to commit, or press **`Cmd+E`** to open the SQL Editor inside your active connection.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Cmd+K` | Open Command Palette |
| `Cmd+P` | Focus table search in sidebar (when connected) |
| `Cmd+E` | Open SQL Editor (when connected) |
| `Cmd+N` | Open Connections screen |
| `Cmd+R` | Refresh active table |
| `Cmd+S` | Commit staged grid changes (single transaction) |
| `Cmd+Enter` | Run SQL query in active tab |
| `Cmd+/` | Toggle keyboard shortcuts cheat-sheet |
| `Double-Click` | Edit cell inline (editable tables with primary key) |
| `Right-Click` | Copy cell value to clipboard |

*(On Linux/Windows, use `Ctrl` in place of `Cmd`.)*

---

## Security Model

- **OS Keychain credential storage:** Passwords are never written to `connections.json`. They are stored exclusively via the platform-native keyring (macOS Keychain, Linux Secret Service, Windows Credential Manager) and removed when a saved connection is deleted.
- **Read-only production connections:** Connections marked `production` execute `SET default_transaction_read_only = on` (PostgreSQL) or `SET SESSION TRANSACTION READ ONLY` (MySQL) and disable grid mutations.
- **Parameterized queries:** All table paging, filters, and staged `UPDATE` / `INSERT` / `DELETE` statements use quoted identifiers and bound parameters (`sqlx`).
- **Destructive SQL confirmation:** Warns before running `DROP`, `TRUNCATE`, or `DELETE` / `UPDATE` without `WHERE` (stripping SQL comments first and inspecting semicolon-separated statements).

---

## Documentation

- [Architecture & Module Guide](docs/architecture.md)
- [Changelog](CHANGELOG.md)
- [Contributing Guide](CONTRIBUTING.md)
- [License (MIT)](LICENSE)

---

## Roadmap

- [x] SQLite support with native **Open File…** picker
- [x] Client-side PII Data Masking (`Cmd+Shift+M`)
- [x] SSL mode configuration & optional CA cert (PostgreSQL & MySQL)
- [x] Run current statement / selected SQL (`Cmd+Enter` vs `Cmd+Shift+Enter`)
- [x] Persistent & renameable SQL tabs (`workspaces.json`)
- [x] Rich Structure introspection (Constraints, Indexes, FKs, quoted DDL, `+ Add` / `Drop Index`)
- [x] Whole-Row Inspector with field search & Process List / Terminate modal
- [x] Cancel running SQL queries (task abort handle + `Cancel` button)
- [x] Type-aware cell editors in Row Inspector (`bool` pills, `ENUM` dropdown, live JSON check, `Set NULL` / `Use Default`)
- [x] Schema sidebar inside SQL Editor (collapsible, lazy columns, click-to-insert)
- [x] `Cmd+F` Find & Replace + live pre-run SQL lint diagnostics (`src/sql_lint.rs`)
- [x] Atomic JSON persistence & `saved_views.json` support (`src/store.rs`) + per-table column visibility memory
- [x] `Cmd+P` quick-open Command Palette shortcut
- [ ] Composite `(schema, table)` keys & composite primary key inline editing
- [ ] SSH tunneling *(requires optional `russh` dependency)*

---

## License

Licensed under the [MIT License](LICENSE).
