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

## Remaining phases

2. Waiting queue — not started at this checkpoint.
3. Medical profile — not started; intended medical data is unencrypted, unlike confidential notes.
4. Repeated appointments — not started.
5. Attachments — not started; intended file bytes are unencrypted. The separate 500 MB synthetic backup/list measurement belongs to this phase and has not been run.

No builds, packaging, app launch, real-data access, dependency installation, push, merge, tag or version change is authorized/performed by this task.
