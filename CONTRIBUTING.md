# Contributing

Thank you for contributing to **DB Client**!

## Development Setup

1. Install a Rust toolchain supporting **Edition 2024**:
   ```bash
   rustup update stable
   ```
2. On macOS, ensure Xcode Command Line Tools are installed:
   ```bash
   xcode-select --install
   ```
3. Clone and run tests:
   ```bash
   git clone https://github.com/yayanbachtiar/db-client.git
   cd db-client
   cargo test
   ```

## Project Layout

See [docs/architecture.md](docs/architecture.md) for a module-by-module overview and async data flow diagram.

## Guidelines

- **Keep UI non-blocking:** Run all database I/O on the `tokio` runtime in `src/app.rs` and report results back via `AsyncEvent` over `std::sync::mpsc`.
- **Never persist passwords in JSON:** Credentials must only be stored through `src/keychain.rs`.
- **Parameterize all SQL:** Use `driver::quote_ident_for` for identifiers and bound parameters in `src/query_builder.rs`.
- **Add unit tests for logic changes:** Pure helpers (`query_builder`, `decode`, `store`, `driver`) should stay covered by `cargo test`.
- **Keep commits focused:** Use concise conventional commit messages (e.g., `feat:`, `fix:`, `docs:`, `refactor:`).

## Packaging (macOS)

```bash
bash scripts/package-macos.sh
```

This produces `target/release/DB Client.app` with an ad-hoc code signature.

## Pull Requests

1. Fork or branch from `main`.
2. Make your changes and ensure `cargo test` passes with no new warnings.
3. Describe the user-facing impact and how you tested it (including PostgreSQL/MySQL versions if database-related).
