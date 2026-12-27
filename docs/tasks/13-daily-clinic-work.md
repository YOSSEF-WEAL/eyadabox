# Task 13 — Daily clinic work

Branch: `codex/daily-clinic-work`, created from the requested `main` tip `9e40435` (v0.2.0), with clean tracked files. `.mece/` is untouched. Implementation proceeds in numbered phases; each is verified and committed before the next begins.

## Phase 1 — Practitioner time off

Schema **6** adds `practitioner_time_off` in migration `0006_practitioner_time_off.sql`, registered in `database.rs`. The table stores inclusive `first_date`/`last_date` local calendar dates, an optional reason (1,000 characters), a positive revision and timestamps, with a cascading practitioner foreign key and practitioner/date index. Migrations 0001–0005 are unchanged. `CURRENT_SCHEMA_VERSION` is 6; `MIN_RESTORABLE_SCHEMA_VERSION` stays **4**. The new table is required only for backups claiming schema 6, not in the version-independent `REQUIRED_TABLES` list. Existing schema-4/5 backups can restore and then upgrade.

| Command | Allowed roles | Contract |
| --- | --- | --- |
| `time_off_list` | Admin, doctor, receptionist | Optional practitioner and inclusive local-date interval; no silent row cap. |
| `time_off_check_appointment` | Admin, doctor, receptionist | Checks every local day touched by a UTC appointment interval, treating its end as exclusive. |
| `time_off_preview` | Admin | Lists scheduled, confirmed and arrived appointments touching the proposed period. No note fields. |
| `time_off_save` | Admin | Creates/edits one period with overlap protection, edit revision and a fresh reviewed appointment snapshot. |
| `time_off_delete` | Admin | Removes exactly the reviewed revision; appointments remain unchanged. |

Every native command resolves the saved session. Writes use IMMEDIATE transactions, bound parameters and IDs/counts-only audit entries. Overlapping periods for one practitioner are refused, including touching inclusive edges; adjacent periods and another practitioner's periods are allowed. Edits/deletes reject obsolete revisions. The review snapshot includes each affected appointment's ID, displayed name, times, status and update timestamp; if those change before saving, the administrator must review again. Time off never cancels or moves an appointment.

Appointment creation, moving and reinstatement of a cancelled appointment recheck time off **inside the appointment write transaction**. Confirmation binds the exact practitioner, UTC start/end and all matching period IDs/revisions. Missing/stale confirmation returns `APPOINTMENT_TIME_OFF`; cancellation is exempt. Editing only notes or status on an unchanged existing booking does not require another confirmation. The existing outside-working-hours acknowledgement remains separate. The form clears confirmation when practitioner, time or status changes, ignores late checks, blocks saving during a failed/pending check and refreshes after a refused save. Frontend services also verify the receipt; native checks remain authoritative.

Local dates use the computer timezone, consistent with scheduling. SQLite's native `localtime`/`utc` conversion supplies native checks without a new crate; the frontend reuses report local-date helpers and constructs calendar end dates by calendar addition, not fixed elapsed days. Valid dates are years 0001–9999, with a final time-off date no later than 9999-12-30 so an exclusive display end exists. There is no arbitrary maximum period length. Time-off reasons are not encrypted. No time-off fields are added to CSV, global search, notifications or print DTOs.

The practitioner profile lists time off for all three roles; only administrators see management controls. Its editor requires an affected-appointment review before saving. The calendar loads periods overlapping its visible local interval, follows the practitioner filter and displays whole-day time-off events in a warning color with practitioner names. English/Arabic text uses `t()`, Arabic dates use `ar-EG`, and the UI uses logical utilities, dark variants and existing controls/modals.

Danger Zone deletion now has a testable, session-checked transaction core. Appointment/patient cleanup retains practitioner time off; practitioner/operational cleanup cascades it. Factory reset uses the existing whole-database move helper, preserving a safety copy before a fresh schema-6 workspace is initialized. The affected Danger Zone audit details now record a safety-backup count instead of its filename. No release version changed.

Stable feature errors: `TIME_OFF_OVERLAP`, `TIME_OFF_STALE`, `TIME_OFF_PREVIEW_STALE`, `APPOINTMENT_TIME_OFF`, plus existing `DATA_INVALID`, `DATA_NOT_FOUND`, `DATA_UNAUTHENTICATED`, `DATA_FORBIDDEN`, `DATA_UNAVAILABLE` and audit/auth availability errors. UI errors are localized. No new dependency is needed.

### Verification and manual checks

Phase-1 automated coverage includes all three roles and revoked/expired/deactivated saved sessions, invalid dates/reasons/filters, inclusive overlap edges, exact confirmation binding, cancelled/unchanged booking exemptions, affected-appointment review, audit failure rollback, all four destructive cleanup actions with new rows, mid-cleanup rollback, schema-4/5 backups restored and upgraded with every old table row preserved (including stored confidential-note bytes), interrupted migration 0006 and retry, current backup validation and whole-database factory movement/fresh initialization. Native tests use temporary/in-memory databases only. Node tests cover DST/year boundaries, inclusive/exclusive edges, changed confirmations, cancelled/unchanged bookings and service write prevention.

Phase-1 checks: **107 Rust tests passed** (97 baseline + 10), **85 frontend tests passed** (77 baseline + 8), TypeScript no-emit passed, and lint passed with **0 errors and the same 5 known warnings**. `git diff --check` and protected migration/dependency checks passed. No runtime or visual verification is implied by these automated results.

- [ ] After a separately authorized launch with disposable data, add/edit/delete time off as admin and confirm doctor/receptionist read-only behavior and direct-invoke refusal.
- [ ] Check single-day and multi-day inclusive periods, adjacent periods, both overlapping edges, cross-midnight appointments and local DST changes.
- [ ] Review active appointments before saving; change one from another window and verify a fresh review is required. Confirm no appointment is automatically modified.
- [ ] Book/move onto time off, acknowledge its dedicated warning, change practitioner/start/end and verify the confirmation clears. Check outside-working-hours acknowledgement independently; cancel a booking and edit an unchanged booking's notes/status.
- [ ] Check whole-day time-off events in all calendar views, practitioner filters and profile history in English and Arabic, light/dark and RTL.
- [ ] Exercise actual backup/import/restore, all Danger Zone actions and factory-reset restart on disposable data. Automated tests cover their cores; no app launch, dialog, restart or visual print check has been performed in this task.

## Phase 2 — Waiting queue (schema 7)

Migration `0007_waiting_queue.sql` adds `appointment_queue`, keyed by appointment with a cascading foreign key. It records nullable arrival/call times, a manual position, closure time and a monotonically increasing revision. The existing appointment status CHECK constraint is unchanged. Current schema is **7**; the minimum restorable schema remains **4**, and backup validation requires the queue table only at version 7 or later. Current-schema test fixtures follow the migration registry rather than hardcoding the latest script list.

`queue_load` and `queue_act` allow all three saved-session roles. Queue results join only appointment IDs/status/scheduled time and patient/practitioner names; they never contain general notes, confidential notes, medical profile data or attachment fields. `queue_load` accepts a canonical half-open UTC day interval (at most 48 hours, allowing DST) and optional practitioner. It returns scheduled/confirmed appointments in that interval **and all unresolved arrivals**, including earlier days. The page explicitly describes that distinction so yesterday's unserved patient does not disappear overnight. No row cap is imposed.

Every native appointment save synchronizes queue membership in its existing IMMEDIATE transaction. New arrivals get the native timestamp and a tail position. Leaving `arrived` closes the entry; returning resets its arrival/call state and increments the same row's revision, so there is no duplicate or stale-action ABA reset. A save that keeps the appointment arrived preserves its known/unknown arrival time and ordering while advancing the revision. Migration backfills all legacy `arrived` appointments in scheduled-time/ID order with **NULL arrival times**, which the UI displays as “Arrival time not recorded”. No time is invented from the scheduled timestamp.

Queue actions are mark arrived, call in, return to waiting, complete, no-show and move up/down. Calling in does not invent a new appointment status; the appointment remains `arrived`. Each action checks the loaded appointment status/update timestamp and queue revision inside a transaction. Reordering also checks the loaded neighbor ID/revision and chooses that neighbor within the active practitioner filter. Status, queue position/state and IDs/counts-only auditing commit together; failures roll back both the appointment and every affected queue row. Calls/returns preserve manual position. Stale state returns `QUEUE_STALE` and the page refreshes for review. Other stable failures use existing native input/session/availability errors.

The `/waiting` page and sidebar entry are available to all roles. It separates waiting, in-room and expected-today groups, displays scheduled time and practitioner separately, and shows recorded waiting duration or the unknown-arrival label. Queue rows retain default arrival order until staff explicitly move them. Refresh follows every action, window focus, visibility return and a **15-second** interval while visible; obsolete responses and unmounted callbacks are ignored. There are no reminders or patient messages.

Queue rows cascade on every appointment deletion, so all four Danger Zone cleanup actions remain valid with both new tables populated. The whole-database factory safety move and backup round-trip tests include populated queue rows as well as time off. The queue table and its data are not added to exports, notifications, search or print payloads.

Phase-2 checks passed: `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1` ran **117 tests**, 0 failures/ignored (107 after phase 1 + 10 new). `npm test` ran **88 tests**, 0 failures (85 + 3 new). TypeScript no-emit passed; lint passed with **0 errors and the same 5 known warnings**. The earlier unrestricted Cargo test attempts were stopped during slow runtime-library compilation; the completed library test run includes all project Rust unit tests. No application or packaging build was invoked. New tests cover roles/revocation, transactional status synchronization, repeated arrival without duplicates, ordering/reordering, call/return/complete/no-show, stale/conflicting actions, invalid ranges, unknown legacy arrival times, migration-7 rollback/retry, backup round trips and cleanup cascades/rollback. Native tests use temporary databases; Node tests cover grouping, waiting-duration handling, concurrency receipts and local DST day ranges. The existing latest-request tests cover the shared guard used by live refresh.

- [ ] In an authorized disposable runtime, mark arrived from both the appointment form and Waiting; call in/return/complete/no-show and verify groups and status updates.
- [ ] Load legacy arrivals, including earlier days, and confirm their scheduled-time order and unknown arrival times.
- [ ] Move rows up/down with all practitioners and one practitioner selected; race two windows and confirm the stale action is refused.
- [ ] Switch filters rapidly, leave/return to the page, hide/show the window and wait through a local midnight; verify current data and 15-second refresh only while visible.
- [ ] Check waiting-duration display and all actions in English/Arabic, RTL, light/dark; verify backup/import/restore and factory-reset restart with queue entries on disposable data.

## Phase 3 — Medical profile (schema 8)

Migration `0008_medical_profile.sql` adds `patient_medical_profiles` and `patient_measurements`, both cascading from patients. Current schema is **8**, and schema-4/5 backups remain restorable and upgrade through the registered additive migrations. The new tables are required only when a backup claims version 8 or later; the version-independent required-table list remains unchanged. Existing general/confidential notes are neither interpreted nor copied into the structured profile. Every existing patient starts with **not recorded**, not “none known”.

`medical_load`, `medical_save_profile`, `medical_save_measurement` and `medical_delete_measurement` all resolve the saved session and require **doctor or administrator** in Rust before querying medical data. Receptionists receive a refusal, including when a patient has no profile. All-role patient, appointment, queue and search DTOs are unchanged. The medical feature uses native persistence only, with no browser/localStorage fallback. The patient page does not request or render it for a receptionist; previously authorized responses are keyed to the current user/role/patient and stale callbacks are ignored.

Allergies have exactly three states: `not_recorded`, `none_known`, and `recorded` with at least one item. The first two require an empty item list. Recorded allergies appear prominently above the patient header; loading/failure is never presented as “no known allergies”. Chronic conditions and current medications are independent text fields. There are up to 100 allergy items of 1,000 characters each and 20,000 characters per conditions/medications field; input is trimmed and NUL characters refused. Profile edits use an optimistic revision.

Measurements are timestamped in canonical UTC, displayed in the computer's local time (`ar-EG` in Arabic), attributed to the saved-session author, and sorted by measurement time newest first. All values are optional but at least one is required, and pressure requires both values. The following deliberately broad **input sanity bounds are not clinical reference ranges**; values receive no normal/abnormal classification or clinical recommendation:

| Field | Unit | Accepted numeric input |
| --- | --- | --- |
| Systolic/diastolic pressure | mmHg | 0–1,000; systolic must be at least diastolic |
| Weight | kg | Greater than 0, up to 2,000 |
| Height | cm | Greater than 0, up to 400 |
| Temperature | °C | 0–60 |
| Pulse | beats/min | 0–1,000 |
| Blood glucose | mg/dL | 0–10,000 |

NaN/infinity, invalid timestamps, missing pressure pairs and empty entries are refused. Zero pulse/glucose are accepted as recorded values rather than interpreted. BMI is calculated only from positive weight and height **in the same entry**, never stored, and never classified. Corrections preserve the original measurement timestamp unless it is changed, including milliseconds and the repeated hour at a DST transition. Only the original author or an administrator can correct/delete a measurement; administrators preserve its original author when correcting. Version checks refuse stale changes.

Profile writes, measurement writes/deletes and their audit entries are atomic. Audit records contain actor/entity IDs and counts, never allergies, diagnoses, medications or measurements. Both tables are **unencrypted**, including in SQLite backups, unlike the separate encrypted confidential-notes feature. Archiving a patient retains this history; clinicians can append/correct it. Patient/operational deletion cascades it, whereas appointment/practitioner-only cleanup retains it. The factory safety-copy/fresh-initialization test includes populated rows in every new table.

No medical fields are added to print DTOs, CSV, notifications or global search. The CSV formatter was extracted into a session-checked core without changing its allowed columns, so tests exercise the actual production projection. Print tests inject extra medical fields and confirm the explicit safe projection drops them, and guard against medical model imports in print components.

Phase-3 checks passed: `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1` ran **126 tests**, 0 failures/ignored (117 + 9 new). `npm test` ran **92 tests**, 0 failures (88 + 4 new). TypeScript no-emit passed, and lint passed with **0 errors and 5 existing warnings**. Whitespace and protected migration/dependency checks passed. Tests cover role/session checks, three allergy states, validation, authorship/stale corrections, audit rollback, newest-first history, receptionist/CSV isolation, cleanup/rollback, migration-8 interruption/retry and backup restore. Existing schema-4/5 and factory tests run against the current registry. Node tests cover the three states, measurement validation, same-entry BMI, safe payload projection and timestamp preservation across a DST fold.

- [ ] In an authorized disposable runtime, compare no profile, explicitly no-known-allergy and recorded allergy states; check the prominent top banner, loading and error wording.
- [ ] As each role, verify medical read/write refusals in direct invokes as well as the page; test author versus another doctor versus admin correction/deletion.
- [ ] Enter each measurement alone, paired pressure, zero pulse/glucose, empty/invalid entries, history dates and same-entry BMI. Confirm neutral values without normal/abnormal flags.
- [ ] Correct values without altering the timestamp, including a DST repeated hour. Race two edits and verify stale protection and IDs/counts-only audit entries.
- [ ] Print/export/search and open notifications as a receptionist with distinctive medical text populated; verify none is exposed. Check restore and each destructive action with all new tables populated on disposable data.

## Phase 4 — Repeated appointments (schema 9)

Migration `0009_appointment_series.sql` adds `appointment_series` and a nullable indexed `appointments.series_id` foreign key. Current schema is **9**; minimum restorable schema remains **4**. Version-specific backup validation checks both the new table and link column. Prior migration bytes and the version-independent required-table list remain unchanged. Old appointment columns and values are preserved, with NULL links for existing rows.

`series_preview`, `series_save` and `series_cancel` allow administrator, doctor and receptionist through saved-session checks. The native preview returns indexed dates, conflicts, time off, working-hours/clock-change flags and stable errors, without writing. Save rechecks every date under an IMMEDIATE transaction, inserts the parent and all visits using the ordinary appointment/queue write core, and audits IDs/counts together. A failed date returns its index and stable code with no saved visit IDs; a midway or final audit failure rolls everything back. Transport errors ask staff to refresh and confirm the result rather than falsely asserting that nothing was saved.

The form supports every positive integer N days/weeks or monthly, with 2–52 included visits. Calendar generation uses the original local date/time; month ends clamp independently to the target month's last day (Jan 31 to Feb 28/29 to Mar 31). UTC calendar arithmetic avoids DST-induced date drift. Each visit keeps the original elapsed duration and local start clock, with milliseconds preserved. Nonexistent local times, including a skipped civil date, remain visible and must be edited or skipped. An unchanged first visit preserves its precise instant during a repeated DST hour; newly entered ambiguous times use the platform's earlier occurrence and the preview displays the resolved instant and offset. A visit crossing an offset change requires explicit working-hours/clock-change acknowledgement. No additional dependency or timezone setting is needed.

Generating dates saves nothing. Staff can edit/skip each date and must request the native preview before explicit group save. Any date/base/rule change invalidates the preview and acknowledgements. Existing and within-batch overlaps block saving; working-hours and time-off confirmations are independent. Time-off receipts bind each visit and current period revisions. Cancelled bookings are exempt like ordinary appointments. Native input validates count, canonical UTC dates, equal duration, patient/practitioner eligibility, fields and conflicts regardless of UI state.

All visits share a series ID and are marked in the main calendar/list. Ordinary editing updates only the selected visit and preserves its link. Cancellation offers this visit or this and all chronologically later visits (inclusive of equal start times), checks the selected loaded state, and changes only scheduled/confirmed visits under one transaction. Completed, arrived and no-show visits stay unchanged; direct ordinary cancellation of these protected series visits is also refused. The cancellation pane states that unsaved edit fields are not applied. There is no whole-series editing or background recurrence job.

Queue synchronization and cancellation audit happen in the same transaction. Patient/practitioner cleanup cascades parents/visits as appropriate; appointment-only cleanup removes empty group parents. All Danger Zone actions and factory safety/restore tests include populated new tables. No new clinical fields enter printing, search or notifications; read DTOs add only the group ID for screen badges.

Phase-4 checks passed: `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1` ran **135 Rust tests**, 0 failures/ignored (126 + 9 new). The first run caught the demo seed using a positional appointment INSERT; it now explicitly names the original columns and the full rerun passed. Whitespace and protected migration/dependency checks passed. `npm test` passed **97 frontend tests**, 0 failures (92 + 5 new). TypeScript no-emit passed; lint passed with **0 errors and the same 5 known warnings**. Tests cover both DST changes, nonexistent/fold times, skipped civil dates, monthly clamping and preview/save separation. Native coverage adds roles/revoked sessions, input limits, stale time-off receipts, conflict recheck, halfway/audit rollback, one-visit edits, protected statuses, stale cancellation, migration-9 interruption/retry, cleanup rollback and backup link validation. Existing schema-4/5 and factory tests use the current migration registry.

- [ ] In an authorized disposable runtime, preview day/week/month rules, 2 and 52 visits, skip/change dates, and verify no rows exist before confirmation.
- [ ] Exercise DST gaps, repeated hours, offset-crossing visits, month ends and year boundaries; verify displayed timezone and fixed elapsed duration.
- [ ] Create conflicts/time off after preview and confirm save refuses the affected dates with no partial group. Check separate hours/time-off confirmations and their invalidation.
- [ ] Edit one visit, cancel this/later, include protected statuses and race two windows. Verify badges, errors, RTL, Arabic dates and light/dark layouts.
- [ ] Use disposable backup/import/restore, Danger Zone actions and factory-reset restart with linked visits. Runtime/dialog/visual checks remain unexecuted.


## Phase 5 — Patient attachments (schema 10)

Migration `0010_patient_attachments.sql` adds `patient_attachments` for indexed metadata and `patient_attachment_bytes` for one BLOB per attachment, with a cascading metadata foreign key. Metadata belongs to a patient (cascade) and optionally an appointment (SET NULL); native validation requires that appointment to belong to the same patient. Current schema is **10**. `MIN_RESTORABLE_SCHEMA_VERSION` stays **4**; both tables are required only for backups claiming schema 10 or later, while `REQUIRED_TABLES` and migrations 0001–0009 remain unchanged. There are no external file references: backup, restore and reset retain a single SQLite database file and preserve identical bytes.

| Command | Allowed roles | Result |
| --- | --- | --- |
| `attachments_list` | All three roles | Metadata only, sorted by file date/creation/ID. Reception receives title, category, date, IDs/link/revision; MIME/size are NULL. Never reads or joins the BLOB table. |
| `attachments_upload` | All three roles | Native picker after metadata validation, then bounded content detection and atomic metadata/BLOB/audit insertion. No frontend path or bytes argument. |
| `attachments_image` | Doctor/admin | Raster image data URL only; a PDF is refused before loading its bytes. |
| `attachments_save_copy` | Doctor/admin | Native save dialog, staged/synced external copy, no opening/launching and no destination path returned to the webview. |
| `attachments_delete` | Doctor/admin | Explicit DELETE confirmation plus loaded revision, with BLOB cascade and audit in one transaction. |
| `attachments_total` | Admin | Sum of metadata byte sizes, no BLOB reads, used by backup settings. |

Every core resolves the saved session and fresh role. Dialogs capture the actor plus saved session creation/expiry values, then recheck them on a fresh connection after the dialog closes (also on cancellation). Upload checks again in its IMMEDIATE write transaction after file IO; save-copy checks again immediately before publishing its staged file. Changed identity/session or revoked access produces a refusal with no upload/external publish. As with the existing auth schema, a same-user re-login with identical second-level creation and expiry fields cannot be distinguished without a separate session-instance identifier. No new global auth mechanism is introduced.

File limits are **10 MB = 10,000,000 bytes per file**, inclusive. Empty/non-regular/oversized inputs fail from native file metadata before a file-sized allocation. Type and extension are checked using at most 64 header bytes and 1,024 tail bytes before the full read: JPEG marker/footer, PNG signature/IHDR/IEND, WebP RIFF/WEBP/chunk/declared size, and PDF version header/EOF. Extensions must match (jpg/jpeg, png, webp, pdf), case-insensitively. SVG, HTML and executables are refused. The full read is bounded to the limit plus one byte, then size, modification time and type are checked again. These are structural type checks, not a full decoder or malware scanner. Invalid image decoding is reported in the preview. There is no new package/crate.

Categories are lab, imaging, photo and other. Title is optional, trimmed, at most 200 Unicode characters with no NUL; date is a required real local calendar date. Original filenames and selected paths are not stored or returned, and audit entries contain only IDs/counts. Upload/delete plus their audits roll back together, including failures after the BLOB operation. Saving a copy uses a uniquely reserved staging directory and rename; an existing destination is left untouched on failure. Destinations within the app-data tree, including canonical/symlink aliases, are refused using the existing backup guard. A completed external copy has a best-effort IDs/counts audit; audit unavailability does not falsely report that the already-published copy failed, matching the backup export/import convention. Backup creation/deletion, import/export and restore auditing now record a generic database ID/count instead of filenames; historical audit rows are retained.

All six attachment commands dispatch native work through `tauri::async_runtime::spawn_blocking`. Large backup creation/deletion, import, export, restore staging and Danger Zone safety/deletion work also run in blocking workers behind async commands, preserving their IPC names and saved-session checks. Restore/factory actions recheck the initiating admin after the potentially large safety/copy work. No dialog/filesystem/path capability is added to the webview. The existing CSP is unchanged: only raster `data:` images are returned for preview. PDF has Save a copy only, with no embedded viewer or automatic opening. The native-only feature has no localStorage file fallback. Patient panels remount on patient/user/role changes and ignore stale list/image callbacks; closing a preview clears its data URL.

Backup settings show the current total in decimal MB, refresh on mount/focus, and explain that new backups include all current attachments while old backups retain their own files. The sum is not an estimate of the full database, WAL or existing backup sizes. **Attachment metadata and file bytes are not encrypted**, including their backups; confidential notes retain their separate existing encryption. Deletion removes active rows, not historical backups, and makes no forensic-erasure guarantee for SQLite/WAL/free pages. Patients/operational cleanup removes both tables' owned rows; appointment/practitioner cleanup retains patient files and clears appointment links. All actions and whole-database factory safety/fresh initialization are tested with every new table populated.

Files and metadata stay out of CSV, printing, global search and notifications. Print tests inject extra attachment fields into both patient and appointment objects and prove the explicit projection omits them; a guard prevents print components from importing attachment models. Native CSV/search tests use actual production projections. Metadata-list tests drop the BLOB table and still load/sum successfully, demonstrating that lists do not fetch bytes.

Phase-5 automated results: `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1` passed **146 Rust tests**, 0 failures, with the separate 500 MB test ignored in the ordinary run (135 + 11 new ordinary tests). The full run also passed after the final asynchronous backup-deletion/audit adjustment. Frontend tests pass **101**, including four new metadata-validation, preview-type, explicit-action and bilingual-error tests. Final TypeScript no-emit and lint checks also passed (0 lint errors, 5 known warnings). Native tests cover content/extension/size boundaries, all roles, session changes and refreshed roles after dialogs, input/appointment ownership, BLOB/audit rollback, stale/confirmed deletion, byte-identical backup/restore, version-specific restore checks, interrupted migration/retry, every cleanup action/rollback and factory safety/fresh rows. An initial test-fixture column typo was corrected before the final run. Native dialogs and full desktop rendering remain unexecuted.

### Separate 500 MB measurement

The ignored test `data::attachments::tests::measure_500_mb_attachment_backup_and_metadata_list` inserts 500 synthetic PDF-like BLOBs of exactly 1,000,000 bytes each into a uniquely named temporary database. It measures the actual standalone SQLite snapshot helper and ten native session-checked metadata list calls for all 500 rows; no BLOB content is included in the serialized list. It is outside the normal test run and deletes its temporary database, sidecars and snapshot through a verified temporary-directory guard, including on assertion failure.

Run explicitly with `cargo test --manifest-path src-tauri/Cargo.toml --lib -j 1 measure_500_mb_attachment_backup_and_metadata_list -- --ignored --nocapture`. Results from the explicit run: **1 passed**, 0 failed/ignored, 146 ordinary tests filtered out. Payload **500,000,000 bytes**; standalone snapshot **501,067,776 bytes**. Snapshot time **12,569.055 ms (12.569 seconds)**. Ten list timings in milliseconds: **5.7090, 3.3376, 3.2751, 19.4286, 3.4068, 3.3972, 3.5817, 8.9337, 3.4395, 3.4654**. Median **3.45245 ms**, minimum **3.2751 ms**, maximum **19.4286 ms**; first call **5.709 ms**. All 500 metadata rows serialized to **91,891 bytes**, with no attachment contents. The entire test (including synthetic insertion, snapshot, reads and verified cleanup) finished in **42.39 seconds**; its temporary directory and files were deleted successfully before the passing result. This Windows local debug-test measurement is one snapshot and ten sequential reads with OS caches in normal use; it does not include native dialog time or production UI decoding and is not a production/runtime latency guarantee.

- [ ] In a separately authorized disposable runtime, upload genuine JPEG/PNG/WebP/PDF files as all roles; check wrong extensions, empty files, 10 MB boundary and oversize inputs in native dialogs.
- [ ] As reception, verify metadata-only display and direct-invoke refusal for images/copy/delete; change identity/role, expire or revoke the session while each dialog is open and verify refusal.
- [ ] Preview each image type, close/reopen quickly, switch patients/users while a response is pending, and check load/decode errors. PDFs must offer copy only and never open automatically.
- [ ] Save copies outside/inside managed directories, cancel dialogs, overwrite an external disposable file and compare bytes. Confirm delete and stale/deleted-row handling.
- [ ] Check optional appointment ownership/link display, archived patients, dates in ar-EG, RTL, dark/light and long titles. Verify metadata/files never appear in printed pages, exports, search or notifications.
- [ ] With large disposable attachments, check window responsiveness during upload, preview, deletion, local/external backup, import, restore staging and safety backup. Automated worker/core checks do not replace this desktop check.
- [ ] Run actual backup/import/restore, all Danger Zone actions and factory-reset restart with populated attachments and confirm active bytes and safety backups. Confirm deleted files remain in older backups as explained.


## Delivery report

All five phases are implemented; no feature phase remains unimplemented. Runtime/manual acceptance items above remain unchecked because this task forbids launching the application. The local commit sequence is:

| Phase | Local commit | Schema | Rust passed after phase | Frontend passed after phase |
| --- | --- | --- | --- | --- |
| Time off | `d2d8c11` | 6 | 107 | 85 |
| Waiting queue | `01caed2` | 7 | 117 | 88 |
| Medical profile | `40d4920` | 8 | 126 | 92 |
| Repeated appointments | `e1852a1` | 9 | 135 | 97 |
| Attachments | This phase's commit, `feat: add patient attachments with native file access and safe backups` | 10 | 146 | 101 |

Changed areas: additive migrations 0006–0010; native registry/restore/cleanup/backup workers in `src-tauri/src/database.rs` and `src-tauri/src/lib.rs`; native modules and tests under `src-tauri/src/data/{time_off,queue,medical,series,attachments}` plus the appointment write/read core and explicit demo INSERT columns; typed APIs under `src/features/{timeOff,queue,medical,series,attachments}`; appointment/time-off/queue/medical/series/attachment components; the three feature hooks; patient/practitioner/appointment/Waiting pages and sidebar/routing; English/Arabic dictionaries; CSV/print/session/migration regression tests; and this report, architecture, README and Unreleased changelog. No new dependency, context provider, filesystem/dialog webview grant or CSP relaxation was added.

Final common checks: `npx tsc --noEmit -p tsconfig.app.json` passed; `npm test` passed **101 tests**, none skipped/failed; `npm run lint` passed with **0 errors and the same 5 pre-existing warnings** in the language/sidebar/theme/auth context exports. The final ordinary Rust run passed **146 tests**, 0 failed and **1 deliberately ignored benchmark**; that benchmark ran separately and passed **1 test**. Its measured snapshot/list results and cleanup are recorded above. Protected migrations/dependencies/CSP/capability comparisons and `git diff --check` pass. All verification used temporary or in-memory data; `.mece/` and real `com.eyadabox.clinicdesk` data are untouched. No build, packaging, app launch, dependency installation, push, merge, tag or release/version change was performed.

Not verified: actual native picker/save dialogs, desktop responsiveness/rendering, visual RTL/dark layouts, print preview, app restart after restore/factory reset, real-world clinic data and production performance. These require the disposable-runtime manual checklist, not a release build. No product decision is currently blocking the implementation; timezone/DST behavior, decimal byte limits, plaintext storage, historical-backup retention and best-effort external-copy auditing are documented above.

## Review follow-up

Fixed after reviewing the five phases:

- Attachments: phone photos/PDFs with extra bytes after the normal end marker are accepted; truncated files are still refused.
- Repeated appointments: a series starts only as scheduled or confirmed. Previously future dates could be saved as arrived and enter the queue. Typing a reason no longer discards reviewed dates; dates show the weekday without seconds or time zone.
- Measurements: a time more than five minutes in the future is refused; editing another field keeps the exact original time.
- Queue: visits left as arrived from an earlier day (over eight hours old) move to a collapsed "left open" group. A clinic working past midnight keeps its current patients.
- Backups: returning to the window no longer clears an export or import result.

Checks after the fixes: 149 Rust tests passed with the 500 MB test ignored, 102 frontend tests passed, type checking passed, and lint reported 0 errors with the 5 known warnings. The new screens have not been tried in a running application.
