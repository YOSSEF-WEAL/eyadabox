# 02 — SQLite Database and Migrations

## Goal

Create the persistent local data foundation before implementing patient or appointment screens.

## Tables

- Migration history: managed transactionally by native rusqlite initialization, compatible with v0.1.5 history in `_sqlx_migrations`.
- `clinic_settings`: clinic identity, contact data, default locale, scheduling defaults, and `session_expiry_days`.
- `staff_users`: local username, password hash, display name, role, active state, profile fields, lockout counters, timestamps.
- `practitioners`: practitioner profile, specialty label, active state, timestamps.
- `patients`: internal ID, name, phone, optional date of birth, sex, address, notes, timestamps.
- `appointments`: patient, practitioner, start/end, status, reason, notes, timestamps.
- `working_hours`: practitioner weekday, start/end time, enabled state.
- `auth_sessions`: persisted local session row (`id`, `staff_user_id`, `expires_at`, `created_at`).
- `audit_log`: local administrative actions that affect data integrity.

Migrations currently applied: `0001_clinic_core_schema`, `0002_auth_security`, `0003_staff_profile`, `0004_sessions_and_settings`.

## Database rules

- Use UUIDs or generated stable text IDs for application entities.
- Enable `PRAGMA foreign_keys = ON` for every connection.
- Add indexes for patient name/phone, appointment practitioner/start time, appointment patient/start time, and active staff usernames.
- Enforce appointment status values with a check constraint.
- Use migrations that are idempotent, versioned, and recorded by native initialization in `_sqlx_migrations`.
- Run compound operations in transactions.
- Never store plaintext passwords. Use a modern password hash in Rust.

## Access layer

- Define TypeScript domain types separate from SQL row types.
- Keep native queries in focused Rust modules under `src-tauri/src/data/`; frontend repository modules under `src/features/<feature>/data/` use typed invoke calls.
- Expose typed use-case services to React screens.
- Convert native/database errors to concise, actionable Arabic/English UI messages.

## Backup design

- Store the live database under Tauri app-data.
- Create timestamped, consistent `VACUUM INTO` backups in an app-managed `backups` directory. The frontend never supplies a filesystem path.
- Create CSV exports for patients and appointments in an app-managed `exports` directory.
- Validate a backup before restore and create a pre-restore safety copy.
- Export/import to a user-selected location is implemented with the `tauri-plugin-dialog` Rust dependency: `export_local_backup` snapshots a managed backup to a user-chosen file (refusing the live database and app-managed backups), and `import_local_backup` validates a user-chosen file with the restore-candidate checks before storing it as a new managed backup. Dialogs and filesystem access stay in Rust; the webview is granted no dialog/filesystem capability and supplies only a validated backup name.

## Acceptance criteria

- A fresh installation creates a database and records migrations.
- Foreign keys and constraints reject invalid relationships.
- Reopening the app retains records.
- Migration failure leaves the prior database usable or presents a recoverable error.

## Implementation record

- Originally used the database plugin; task 09 removes that bridge and preserves its migration history using native initialization.
- Added migration `0001_clinic_core_schema.sql` with clinic, staff, practitioner, patient, appointment, working-hours, and audit tables plus indexes and constraints.
- Added typed SQLite repository implementations for patients, practitioners (including working hours), appointments, and clinic settings. The UI calls their feature services only.
- At runtime, Tauri selects the SQLite repositories; browser-only execution keeps the existing local-storage demo repositories.
- A new desktop database records the applied migrations in `_sqlx_migrations`; the app then creates the single `default` clinic settings row. Linked demo clinic, practitioner, patient, and appointment records are **not** created on a normal desktop launch.
- Native database schema and development runtime were verified after completing the local Rust/MSVC/Windows SDK prerequisites. No installer or release package was created.

## Phase change

Desktop development is active (see `PROJECT_RULES.md`). Native SQLite initialization and migrations are live in the desktop app; the browser/Vite runtime still uses local-storage demo repositories for UI development and never initializes SQLite.
