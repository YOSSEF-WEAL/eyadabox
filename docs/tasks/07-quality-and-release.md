# 07 — Quality Assurance and Windows Release

## Goal

Prepare a reliable installer only after the MVP has passed functional verification.

## Verification checklist

- Fresh database creation and migration upgrade path
- Patient and appointment CRUD persistence after restart
- Appointment conflict and input validation handling
- English and Arabic RTL usability
- Backup and restore recovery path
- Offline behavior with network disabled
- Installer/uninstaller behavior and retained app data
- Package size, startup time, and idle memory measurement on Windows 10 and 11

## Release deliverables

- Tauri Windows executable and NSIS installer
- Product icon, name, version, and identifier
- Installation, backup, and restore documentation
- Known limitations and local-data responsibility notice

## Important

Build and packaging commands are intentionally not run by the agent. Ask the user to run or explicitly authorize the exact required command when this phase is reached.

## Current status

- Not started as a formal verification pass. The checklist above has not been executed end to end, and manual clinic testing has not been established as passed. [v0.1.5 is published](https://github.com/YOSSEF-WEAL/eyadabox/releases/tag/v0.1.5).
- Focused unit tests were added during the 2026-10-18 wave for phone normalization, patient/appointment/staff services, working-hours evaluation and demo-seeding gating (`*.test.mjs`, run with a Node `--test`-capable runtime). They now run through `npm test`, including on Windows. A focused run passed; the full release verification checklist remains outstanding.
- Native Rust unit tests for restore validation, rollback, password hashing, session expiration and revocation, and external backup snapshots were executed with the user-authorized `cargo test --manifest-path src-tauri/Cargo.toml` (51 passed on 2026-10-18). This is not a substitute for testing the desktop UI or installer.
- TypeScript no-emit checking and `npm run lint` passed; lint still reports five existing Fast Refresh warnings in context/provider modules.
- A full backup/restore cycle and every destructive Danger Zone action still require a one-time manual smoke test on disposable data before release.
