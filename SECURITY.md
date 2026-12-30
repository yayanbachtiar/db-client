# Security Policy

## Supported Versions

Security fixes are provided for the latest release line:

| Version | Supported |
| :--- | :--- |
| `0.1.x` (latest) | Yes |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, report them privately using GitHub Security Advisories:

https://github.com/yayanbachtiar/db-client/security/advisories/new

When reporting, please include:

- A description of the vulnerability and its potential impact
- Steps to reproduce or a proof of concept
- Your OS, Latch (`db-client`) version, and database engine/version (if applicable)

You should receive an acknowledgment as soon as possible, and we will coordinate
with you on a fix and disclosure timeline.

## Areas of Particular Interest

- Credential handling and OS keychain integration (`src/keychain.rs`)
- SQL injection or identifier quoting issues (`src/query_builder.rs`, `src/driver.rs`)
- Bypasses of read-only `production` connection enforcement
- Bypasses of the destructive SQL confirmation guard
