# Local authentication and first-run onboarding

## Completed

- The installed Tauri application owns authentication commands and the session. React receives only a safe user shape: id, display name, username, role, and optional profile fields.
- First launch opens `/setup`; it creates the first active administrator atomically. A database with old metadata-only staff records still opens setup until it has a credentialed account.
- Passwords are hashed natively with Argon2id and a random salt. Password hashes never cross the Tauri invoke boundary and are never selected by React.
- `/signin` supports local username/password login. Failed attempts are recorded in SQLite; the fifth failure locks the account for 15 minutes. Login, logout, and onboarding write audit records.
- Sessions are **persistent and expiring**, stored in the `auth_sessions` table (migration `0004_sessions_and_settings`). The signed-in user is validated against the live database on every app start and on every privileged command. The expiry period is the `clinic_settings.session_expiry_days` value (default 30 days), configurable in Settings. Signing out deletes the local session row. An in-memory cache in Rust avoids a database read for the common case but is not the source of truth.
- Dashboard routes require a native authenticated session. `/staff` and `/settings` additionally require the administrator role.
- The browser/Vite runtime displays a localized message that secure sign-in requires the installed desktop app; it does not imitate authentication.
- Administrator credential provisioning is implemented: `admin_create_staff_credentials`, `admin_reset_staff_password`, and `admin_set_staff_access` re-validate an active administrator on every call, enforce the password policy, write audit events, and enforce the last-active-credentialed-administrator guard. The Staff page exposes a Set/Reset password action and a credential status badge.
- A signed-in user can change their own password through the native `change_password` command, which verifies the current password before updating the hash. No public sign-up or unauthenticated password-reset screen exists.

## Security boundary and limitation

The application is offline-first. Its SQLite file lives in the operating-system app-data directory, rather than beside the installed executable. A person with local operating-system access can still inspect or copy that database. Argon2id protects password disclosure, but device-level access control, disk encryption, and Windows user accounts remain part of deployment security.

The Tauri SQL plugin is granted `sql:default` and `sql:allow-execute` for the clinic database, so any local session that can run the app can also issue arbitrary `SELECT`/writes against every table in that database, independent of the logged-in role. Native role checks protect the command boundary, not the SQL bridge. UI code must never query `password_hash` or implement password verification.

## Outstanding work and backup import/export

- **Private clinical notes**: doctors and the clinic administrator must be able to read them; receptionists must not. The current SQL bridge and access to the database file expose plaintext, so no private-notes table or UI has been added. A design for encrypted note contents, per-user password-derived key wrapping, session locking, and backup compatibility is recorded in `.mece/cells/20261018-notes-design/REPORT.md`. It requires approval to add `ring` and `zeroize` as direct dependencies and a decision on recovery if all authorized passwords are lost. The existing patient and appointment notes are not confidential. Encryption alone would not prevent a local user with SQL write access from deleting or corrupting the encrypted records.
- **Client-side export/import to a user-selected folder**: implemented for backups through native save/open dialogs (`tauri-plugin-dialog`) that run entirely in Rust; the webview is granted no dialog/filesystem permission and passes only a validated backup name. Imported files are snapshotted and validated, and the live database is replaced only through the confirmed restore flow. App-managed backup and CSV export also exist.

## Verification status

Native Rust unit tests and focused frontend tests have been executed during the current wave. The full sign-in, session-persistence, staff-credential, password-change, and restore flows still require a manual desktop smoke test on disposable data before release.
