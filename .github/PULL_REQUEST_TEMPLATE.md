## Summary

<!-- Briefly describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix (`fix:`)
- [ ] New feature (`feat:`)
- [ ] Documentation (`docs:`)
- [ ] Refactor / cleanup (`refactor:`)
- [ ] Build / CI / packaging (`chore:` / `ci:`)

## Checklist

- [ ] `cargo test` passes with no new warnings
- [ ] UI remains non-blocking (database I/O runs on the `tokio` runtime in `src/app.rs`)
- [ ] No passwords or secrets are persisted in JSON (credentials use `src/keychain.rs`)
- [ ] SQL queries use quoted identifiers (`driver::quote_ident_for`) and bound parameters
- [ ] Added or updated unit tests for logic changes (if applicable)

## How Tested

<!-- OS, Latch version, and database engine/version tested (e.g. macOS, PostgreSQL 16 / MySQL 8.0 / SQLite 3). -->

## Screenshots (if UI change)

<!-- Attach before/after screenshots if applicable. -->
