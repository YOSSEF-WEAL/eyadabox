# Architecture

## Runtime

Tauri 2 owns the Windows application window, native lifecycle, secure command boundary, and installer. React renders the user interface. SQLite is a single local database stored in the Tauri application-data directory.

```
React feature screen
  -> typed feature service
  -> typed native invoke -> session/role-checked Rust command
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

- The webview has no database query capability. Native commands resolve the persisted session and enforce roles for every clinic operation. Someone with direct access to the database file can still read or change it, including roles and sessions. Confidential clinical notes are encrypted and limited to doctors and administrators (see [task 10](tasks/10-private-clinical-notes.md)); existing patient/appointment notes are visible to all signed-in roles.
- Local sessions are stored in the same database, so the session row is subject to the same device-level access assumptions as the rest of the data.
- The destructive Danger Zone actions, the full backup/restore cycle, and session persistence have not been exercised against real clinic data; a one-time manual smoke test on disposable data is required before release.
- The workspace-reset recovery path writes a fail-closed marker before moving any database file. If a partial move cannot be fully rolled back, the marker is kept and the app refuses to open (or recreate) the database until the file state is resolved from the preserved safety copies; recovery is manual.

## Native database lifecycle

Rust applies a pending restore before any database is opened. The webview recovery gate then invokes native initialization; failures show recovery rather than aborting app setup. Initialization preserves the v0.1.5 `_sqlx_migrations` schema, descriptions, and SHA-384 checksums over the unchanged migration bytes. Each migration and its history row commit together. Invalid history, failed rows, and newer schemas fail closed. All native connections enable foreign keys and a five-second busy timeout; the live database keeps WAL.

The default clinic-settings row is initialized natively. Demo data requires both Vite development opt-in (`VITE_SEED_DEMO_DATA=true`) and a debug Rust binary; release IPC cannot seed it. Healthy workspace reset requires a persisted admin session. Structural recovery remains available without authentication, while operational access failures never authorize a reset. See [task 09](tasks/09-native-data-access.md) for the command matrix, checks, and disposable-data checklist.

## Practitioner time off (schema 6)

`practitioner_time_off` stores inclusive whole local dates, a reason and an optimistic revision, with `ON DELETE CASCADE` from practitioners. All signed-in roles can read periods; native administrator checks protect preview/create/edit/delete. Scheduling compares UTC appointment spans against the computer's local dates in the native write transaction. Time-off acknowledgement binds the practitioner, times and matching period revisions and is separate from working-hours acknowledgement. Administrator saves recheck the reviewed active-appointment snapshot and never modify those appointments. Schema-4/5 backups remain restorable; the new table is required only for schema 6. See [task 13](tasks/13-daily-clinic-work.md).

## Waiting queue (schema 7)

`appointment_queue` stores arrival time, manual position, call time, closure and a monotonic revision without extending appointment statuses. Appointment saves synchronize this row in the same transaction. `queue_load`/`queue_act` resolve every signed-in role natively; actions compare loaded appointment/queue versions, including a neighbor version for reordering. The Waiting page shows today's expected appointments plus all unresolved arrivals, with unknown legacy arrival times kept distinct, and refreshes on actions/focus/visibility and a visible-only 15-second interval. The queue cascades with appointment deletion and is included atomically in SQLite backups and factory safety copies, while its fields stay out of exports, printing, notifications and search.

## Medical profile (schema 8)

Medical data lives in separate `patient_medical_profiles` and `patient_measurements` tables, with patient-owned cascades and version-aware backup validation. All four medical commands resolve the saved session and require a doctor or administrator before reading any values. Existing all-role patient/appointment/queue DTOs and CSV/print projections contain none of these fields. The page's local hook is keyed by patient/user/role; no additional global provider or browser medical store is added. Allergy absence is explicitly not recorded until a clinician records none known or specific items. Measurement author and revisions protect corrections/deletions; BMI uses only same-entry weight/height and is not stored. All changes audit IDs/counts atomically. These tables and their backups are **not encrypted**; confidential notes remain a separate encrypted feature. See [task 13](tasks/13-daily-clinic-work.md) for input limits and checks.

## Repeated appointments (schema 9)

`appointment_series` groups visits through nullable `appointments.series_id`; ordinary edits preserve the link and change one appointment only. Saved-session series commands allow all roles. A write-free preview exposes per-date conflicts/time off/working-hours flags; explicit save rechecks under one IMMEDIATE transaction and reuses appointment/queue persistence, rolling back every visit on failure. The client generates local wall-clock recurrences with anchored month-end clamping and fixed elapsed duration, rejects nonexistent local times, and invalidates review after edits. Cancellation checks loaded state and updates only scheduled/confirmed visits in the selected scope. Cleanup removes empty parents and backups use version-specific table/column checks, preserving restore support from schema 4. See [task 13](tasks/13-daily-clinic-work.md).

## Patient attachments (schema 10)

`patient_attachments` contains indexed metadata; `patient_attachment_bytes` contains a cascading BLOB, keeping snapshots/restores/resets atomic and single-file. Patient deletion cascades both; appointment deletion clears the optional same-patient link. All roles can upload/read metadata, with MIME/size withheld from reception; native clinician checks protect images, copies and confirmed deletion. Lists/totals never read BLOBs. Native dialogs capture/recheck saved-session identity and fields, bounded reads detect content and matching extensions before full allocation (10,000,000-byte maximum), and staged copy destinations reuse the managed-data path guard. Raster data URLs use the existing CSP; PDFs are save-copy only. Async commands dispatch attachment and large backup/safety work to blocking workers. Metadata and files are **unencrypted**, excluded from export/search/printing/notifications, and remain in old backups after active deletion. Schema-4/5 backups still restore and upgrade through version-aware validation. See [task 13](tasks/13-daily-clinic-work.md) for roles, IO/audit limits, measurements and manual checks.

## Clinic specialty selection (schema 11)

`src/features/specialties/catalogue.json` is the sole shared definition of 16 specialties, 35 versioned forms and their fields/choices/limits, and ordered measurement offerings. TypeScript imports it and Rust embeds the same bytes. English and Arabic label references are checked on both sides.

`clinic_specialties` stores one primary and up to five additional choices; `clinic_settings.specialties_revision` protects concurrent changes. Existing installations get `general` without interpreting practitioner text. First setup requires a known specialty and commits its choice, administrator, audit and session together. All signed-in users may read selection IDs/revision; admin-only preview/save recheck the persisted session and selection in IMMEDIATE transactions. Preview reads only hidden-form counts, never record values. Saving changes selection/revision and its IDs-only audit; it never rewrites patient or medical records. The admin Settings tab requires preview and confirmation and retains refused choices. Existing Settings access is unchanged.

Restore requires schema-11 selection tables/columns conditionally, outside `REQUIRED_TABLES`; schema-4–10 backups still restore and upgrade as general, while a schema-11 backup brings its own choice. Existing cleanup operations retain selection. No new encryption is introduced: structured medical data remains unencrypted, separate from confidential notes. See [task 14](tasks/14-clinic-specialties.md) for phase status, checks and remaining work.

## Reports and dedicated printing

Calendar screens use the session-checked `appointments_range` joined projection for their FullCalendar visible period (half-open UTC, at most 380 elapsed days including year padding). Rows contain patient/practitioner labels and historical archive/active state, with no note fields. Dashboard reads today's rows, a native registration count and the next five eligible appointments without a future horizon in one read snapshot. Notifications query scheduled/confirmed rows through an inclusive upper bound without hiding old overdue work. The unused all-history `appointments_list` API has been removed; exact-ID editing and per-patient history remain separate. Local-day boundaries and Saturday week starts are shared with reports. See [task 12](tasks/12-appointment-ranges.md) for contracts, measurements and runtime checks.

Daily schedule printing now consumes the same joined day-range query with its optional practitioner filter, avoiding all-history loading and per-patient lookups. Explicit safe print DTOs still exclude every note field; settings and practitioner headings are separate reads, while each appointment's labels are joined atomically.

Administrator reports use `reports_load` through the typed reports feature API. Rust resolves the saved administrator session, validates up to 366 contiguous local-day intervals supplied as UTC instants, and aggregates status totals, daily/practitioner breakdowns and clinic-wide registrations in one read transaction. Range membership is appointment start time in `[from,to)`; archived patients and inactive practitioners remain in history. The UI uses local civil midnights across DST and Saturday-start report weeks, and ignores late responses to obsolete filters.

All signed-in roles can print a daily schedule or patient summary using existing narrow read commands; report printing stays behind the administrator page. Print services build explicit allowed-field DTOs that exclude general and confidential notes. A temporary dedicated portal is the only document exposed by A4 print CSS, with English/Arabic direction and a clinic header. The portal is removed after printing, cancellation, failure or navigation. The normal app (including an unlocked confidential panel) is hidden from printing. The optional historical practitioner list includes inactive profiles without changing active-only scheduling behavior. See [task 11](tasks/11-reports-and-printing.md) for definitions, limits, test results and the unexecuted visual print checklist.

## Specialty measurements and records (schemas 12–13)

`patient_measurements.extra_json` holds the added measurement fields; limits come from the catalogue. New rows offer the selected specialties' fields, history shows every stored value, and corrections never drop a hidden one.

`clinical_courses` and `clinical_entries` hold catalogue-validated JSON with the form ID and version. Every write rechecks role, current selection, ownership, revision and values in one IMMEDIATE transaction; an entry and its optional measurement commit together. Forms outside the current selection are readable but refuse create, update and delete. Changing specialty never touches a record. Pregnancy weeks, ages, ratios and remaining sessions are calculated, never stored. These records are **unencrypted**, doctor/admin only, and excluded from CSV, printing, search and notifications. Adding any catalogue ID after release requires a schema version increase. See [task 14](tasks/14-clinic-specialties.md).

## Automatic backups

`auto_backup.rs` runs one background thread. It publishes a staged and validated copy when the newest automatic one is over 4 hours old, then keeps the newest copy per local day for 7 days. `initialize_database` copies an existing older database before migrating it. Schedule and retention come from managed file names, not the database, and only exact automatic/upgrade names are ever removed. Failures are kept in memory and shown to administrators. Copies stay in the local `backups` folder. See [task 15](tasks/15-automatic-backups.md).

`data/billing.rs` keeps prices, invoices and payments as whole piastres. Issued invoices and payments are never edited: cancellation records the refund and the void in one transaction. Doctors have no access, and reception reads only the current day's collection. See `docs/tasks/16-clinic-billing.md`.

`data/visits.rs` stores one short visit record with its ordered medicines. Detailed examinations stay in `clinical_entries`. Only administrators and doctors have access, and the print projection leaves out the complaint, internal notes, allergies and author. See `docs/tasks/17-visits-and-prescriptions.md`.
