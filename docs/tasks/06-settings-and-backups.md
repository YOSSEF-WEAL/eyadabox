# 06 — Settings and Backups

## Goal

Give an administrator the minimum control required to run and protect a local clinic installation.

## Features

- Clinic name, phone, address, default appointment duration, and session-expiry days.
- Practitioner management and weekly working hours.
- Local staff account management, roles, and administrator credential provisioning/reset.
- Theme and language preference.
- App-managed backup creation and listing, restore (typed `DELETE` confirmation), and backup deletion.
- Export a managed backup to, and import one from, a user-chosen file through native save/open dialogs.
- Admin-only Danger Zone: delete appointments / patients / practitioners / operational data, CSV export, and factory reset.
- Native app-update check, download, and restart for published signed releases.

## Security behavior

- Passwords entered in the form are sent to native commands for Argon2id hashing; password hashes are never returned to the UI.
- Backup, restore, export, and destructive actions re-verify an active administrator in Rust on each call. External backup import/export record audit events on a best-effort basis after the file operation succeeds; a failed audit insert does not reverse or misreport the completed file operation.
- Restore validates the chosen backup (integrity, foreign keys, schema and migration checksums) before replacing data, and creates a timestamped safety copy of the current database first; it then restarts the desktop app.
- Backup and export names/paths are derived natively from the app-data directory; the frontend never supplies a filesystem path.
- Export/import use the native dialog plugin entirely inside Rust (`tauri-plugin-dialog`); the webview is granted no dialog or filesystem capability and passes only a validated managed-backup name. An imported file is snapshotted and validated (integrity, foreign keys, schema, migration versions and checksums) into a new managed backup; the live database is only replaced later through the confirmed restore flow. Export fails closed if the chosen destination resolves anywhere inside the canonical app-data directory (the live database and its WAL/SHM sidecars, restore markers, CSV exports, every managed backup, and subdirectories), resolving symlinked parents and existing files, and both commands re-check that the same admin session is still active after the dialog closes before writing.

## Acceptance criteria

- Settings survive application restart.
- A backup can be created and exported to an app-managed location without exposing arbitrary filesystem access to the frontend.
- Restore prevents invalid files from replacing the live database.
- A managed backup can be exported to, and a validated backup imported from, a user-chosen file through a native dialog without exposing a filesystem path or capability to the frontend.

## Implementation record

- Added the clinic settings service and browser repository for the web phase.
- Clinic name, contact details, address, default appointment duration, and session-expiry days persist locally.
- Practitioner weekly working hours persist through the practitioner feature; native backup/restore is implemented in the desktop phase.
- The configured default appointment duration controls the time prefilled when a new booking starts from the appointments calendar.
- Practitioner creation, editing, and read-only details use dedicated pages because weekly working hours are too detailed for a modal.
- Local staff management at `/staff` uses browser and SQLite repositories behind the staff service. The form manages display name, username, role (`admin`, `receptionist`, or `practitioner`), active state, and optional initial credentials. A status badge shows whether credentials exist, and administrators can reset passwords.
- The SQLite table stores the established `doctor` value for the product-facing `practitioner` role, so the database schema remains unchanged.
- The native staff commands enforce password policy and protect the last active administrator with credentials. Create and update operations use transactions; password reset invalidates the affected session. Desktop behavior still needs a smoke test on disposable data.
- The browser demo repository includes sample staff records. Desktop demo seeding is an explicit development-only option; the first real administrator is created through onboarding.
- Admin backup/restore, CSV export, backup deletion, factory reset, and the Danger Zone UI are implemented natively; the destructive paths have not been exercised against real clinic data.
- External backup export/import is implemented with the `tauri-plugin-dialog` Rust dependency: `export_local_backup` writes a standalone snapshot of a managed backup to a user-chosen file (refusing any destination inside the canonical app-data directory, including symlinked parents and existing files that resolve there), and `import_local_backup` validates a user-chosen file with the existing restore-candidate checks and stores it as a new managed backup. Both are admin-only, re-check that the same admin session is still active after the dialog closes, audit best-effort (a completed side effect is never reported as failed merely because the audit insert failed), and cancel harmlessly. Export snapshots are staged in a uniquely reserved temporary directory so concurrent exports cannot collide. No dialog/filesystem permission is granted to the webview. The full cycle still needs a manual smoke test on disposable data.
