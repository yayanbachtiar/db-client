# Latch

*Query fast. Commit safely.*

A fast, native desktop database client for **PostgreSQL**, **MySQL**, and **SQLite**, built with **Rust**, **egui**, and **sqlx**.

No Electron. No background daemons. Passwords stay in your OS keychain, data edits are staged before commit, and destructive SQL requires explicit confirmation.

![Version](https://img.shields.io/badge/version-0.1.5-blue)
![Rust](https://img.shields.io/badge/rust-2024%20edition-orange)
![Databases](https://img.shields.io/badge/db-PostgreSQL%20%7C%20MySQL%20%7C%20SQLite-2563eb)
![License](https://img.shields.io/badge/license-MIT-green)

---

## Key Features

### Connection-Scoped Workspace
- **Connections-first launch:** Starts on the Connection Manager so Data Grid and SQL Editor are always bound to an active database connection.
- **Per-connection session isolation:** SQL tabs and table filters are scoped per connection and preserved when switching between connections.
- **Explicit disconnect & uncommitted guards:** Switching connections or disconnecting with staged edits triggers a confirmation modal before anything is discarded.
- **URL quick-import:** Paste a `postgres://` or `mysql://` connection string to populate the form automatically.
- **Environment tags:** Mark connections as `local`, `staging`, or `production (read-only)`. Production connections enforce read-only sessions and block grid writes.

### Data Grid & Staging Workflow
- **Virtualized table grid:** Smooth horizontal and vertical scrolling powered by `egui_extras::TableBuilder`.
- **TablePlus-style staging:** Double-click any cell (or use **+ Row**, **Duplicate**, or **Delete Row**) to stage changes locally. Inspect the generated **Diff** drawer before committing everything in **one atomic transaction** (`Cmd+S`).
- **Accurate pagination:** Fetches `page_size + 1` rows so the Next page button never leads to an empty page. Supports `25 / 50 / 100` rows per page.
- **Server-side filtering & sorting:** Add typed filter chips (`=`, `!=`, `>`, `<`, `>=`, `<=`, `ILIKE`) and click column headers to sort.
- **In-page quick search:** Filter currently loaded rows instantly with the `"Cari di halaman..."` box.
- **Column visibility picker & Structure view:** Show/hide columns, inspect table schema (`PK`, data type, numeric flags), and copy `CREATE TABLE` DDL.
- **Cell Inspector panel:** View and edit long values or pretty-printed JSON in a side panel, see column quick stats (`min`, `max`, `avg`, `sum`, `null`), and copy `UPDATE` / `DELETE` SQL snippets.
- **One-click exports:** Copy grid or query results as **CSV**, **JSON**, or SQL **`INSERT`** statements.

### SQL Editor & Safety Guards
- **Multi-tab SQL editor** with syntax highlighting, SQL formatter, tab duplication, and quick dialect-aware snippets (`SELECT *`, `COUNT`, `TABLES`, `VERSION`).
- **Destructive SQL guard:** Intercepts `DROP TABLE/DATABASE/SCHEMA`, `TRUNCATE`, and `DELETE` / `UPDATE` statements missing a `WHERE` clause — even after `--` line or `/* ... */` block comments or in multi-statement batches.
- **Persistent history & saved queries:** Deduplicated query history (newest 25) and named query bookmarks stored locally in your app data directory.

### Themes & Navigation
- **Two built-in themes:** Toggle between **Neo-Brutalism** (high-contrast borders & hard shadows) and **Clean Light** anytime.
- **Command Palette (`Cmd+K`):** Jump to tables, switch connections, toggle panels/themes, or run workspace actions from the keyboard.
- **Built-in shortcuts cheat-sheet (`Cmd+/`):** Always one keypress away.

---

## Installation

### Option 1: macOS Release Bundle
1. Download `Latch.app` (or the release archive) from the [GitHub Releases](https://github.com/yayanbachtiar/db-client/releases) page.
2. Move `Latch.app` into `/Applications`.
3. Because release builds are ad-hoc signed, if macOS Gatekeeper warns on first launch, right-click the app and choose **Open** (or run `xattr -dr com.apple.quarantine "/Applications/Latch.app"`).

### Option 2: Build from Source

**Prerequisites**
- Rust toolchain supporting **Edition 2024** (`rustup update stable`)
- On macOS: Xcode Command Line Tools (`xcode-select --install`)
- On Linux: standard GUI/TLS development packages (`libxkbcommon-dev`, `libwayland-dev`, `libssl-dev`, `pkg-config`)

```bash
git clone https://github.com/yayanbachtiar/db-client.git
cd db-client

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

- Composite `(schema, table)` keys for tables sharing names across schemas
- Composite primary key support for inline editing
- Run current statement / selected SQL (`Cmd+Enter` vs `Cmd+Shift+Enter`)
- Cancel running queries and persistent/renameable SQL tabs
- Schema sidebar inside SQL Editor
- Dedicated `Cmd+P` "Open Anything" fuzzy modal & `Switch Database` action
- SSL mode configuration and SSH tunneling

---

## License

Licensed under the [MIT License](LICENSE).
