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

## Remaining phases

3. Medical profile — not started; intended medical data is unencrypted, unlike confidential notes.
4. Repeated appointments — not started.
5. Attachments — not started; intended file bytes are unencrypted. The separate 500 MB synthetic backup/list measurement belongs to this phase and has not been run.

No builds, packaging, app launch, real-data access, dependency installation, push, merge, tag or version change is authorized/performed by this task.
