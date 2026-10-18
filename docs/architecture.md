# Architecture

## Runtime

Tauri 2 owns the Windows application window, native lifecycle, secure command boundary, and installer. React renders the user interface. SQLite is a single local database stored in the Tauri application-data directory.

```
React feature screen
  -> typed feature service
  -> Tauri SQL plugin / narrow Rust command
  -> SQLite database in app-data directory
```

There is no HTTP API, localhost server, cloud dependency, or background Node.js process.

## Standard assumptions for the first version

- One clinic installation can contain multiple practitioners.
- Local staff accounts have `admin`, `doctor`, or `receptionist` roles. This is access control within the application, not protection from a Windows administrator with direct disk access.
- A patient has one record, a stable internal ID, contact details, optional demographic data, and clinical/admin notes.
- An appointment belongs to one patient and one practitioner and has a start/end time and lifecycle status.
- Scheduling validates overlaps for the same practitioner and is based on configured working hours.
- The first release has no cloud synchronization, electronic prescription integration, insurance claims, online booking, or payment gateway. These can be added as separate modules later.

## Data protection

The database is protected through an explicit local backup and restore flow rather than an arbitrary file-export flow:

- Backups are consistent SQLite `VACUUM INTO` snapshots written to an app-managed `backups` directory; the frontend supplies a backup name, never a filesystem path.
- Restore first validates the selected backup (integrity, foreign keys, required schema and migration checksums) and then creates a timestamped safety copy of the current database before replacement, and restarts the app.
- Admin-only CSV exports for patients and appointments are written to an app-managed `exports` directory.
- An administrator can export a managed backup to, or import one from, a user-chosen file through native save/open dialogs implemented entirely in Rust (`tauri-plugin-dialog`); the webview passes only a validated backup name and is granted no dialog or filesystem capability. Imported files are snapshotted and validated before being stored as a new managed backup, and the live database is replaced only through the confirmed restore flow.

Writable data is stored only in the operating-system application-data directory, never beside the installed executable. Updates preserve that directory and never reset user data.

## Current limitations

- The Tauri SQL plugin grants `sql:allow-execute` across the clinic database. A local session able to use the bridge can read tables and modify staff roles or sessions; native role checks alone therefore do not establish a security boundary against an intentionally malicious local user. Private clinical notes are not implemented. The proposed encrypted-notes design and its limits are documented in `.mece/cells/20261018-notes-design/REPORT.md`.
- Local sessions are stored in the same database, so the session row is subject to the same device-level access assumptions as the rest of the data.
- The destructive Danger Zone actions, the full backup/restore cycle, and session persistence have not been exercised against real clinic data; a one-time manual smoke test on disposable data is required before release.
- The workspace-reset recovery path writes a fail-closed marker before moving any database file. If a partial move cannot be fully rolled back, the marker is kept and the app refuses to open (or recreate) the database until the file state is resolved from the preserved safety copies; recovery is manual.
