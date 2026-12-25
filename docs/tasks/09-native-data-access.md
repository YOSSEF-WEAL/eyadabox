# 09 — Native data access

## Design

The webview no longer has database query permissions, a database plugin, or query text. Its five existing SQLite repositories keep their public interfaces and invoke typed Rust commands. Feature services and browser repositories retain their behavior. Rust owns database initialization, input validation, queries, and transactions. No command accepts a caller role or actor ID; staff roles in administrative write payloads describe the target account only. Every clinic operation resolves the persisted, unexpired session and active, credentialed user using `resolve_session_user`. Password hashes never appear in command results.

Startup applies pending restore/factory-reset work before opening the live database. Setup stores any restore failure instead of aborting Tauri startup. `DatabaseRecoveryGate` awaits `initialize_database`; either startup or initialization failure shows its existing recovery UI. Normal command connections cannot create a missing database and refuse access until initialization succeeds. Both initialization and recovery reset share the lifecycle mutex. The recovery marker is checked before opening or creating a database; incomplete rollback still requires manual file recovery from preserved safety copies.

`database.rs` preserves the original `_sqlx_migrations` definition, versions 1–4, registration descriptions, and SHA-384 checksums over the unchanged migration bytes. It validates the complete recorded prefix, refuses checksum/description mismatches, unsuccessful rows, gaps and newer versions, and applies each pending migration together with its bookkeeping row in an IMMEDIATE transaction. Existing successful migrations are never rerun. Migration failures roll back schema changes as well as bookkeeping. `sha2` 0.10.9 was already in Cargo.lock and is the only newly direct dependency. No existing package version was upgraded.

Every production native connection, including backup validation/snapshot connections, enables foreign keys and a five-second busy timeout. Initialization retains WAL and creates the default settings row without replacing existing settings. Native demo seeding is transactional and idempotent. It requires the Vite development opt-in (`VITE_SEED_DEMO_DATA=true`); the IPC boolean carries that opt-in, and Rust independently refuses seeding in release binaries. The former frontend seeding queries are gone. Its development gate test remains in Node; default-row, sample-record, idempotence and rollback coverage moved to Rust.

Appointment overlap detection and its write run together under an IMMEDIATE transaction. Cancelled appointments do not occupy time, touching boundaries are permitted, and updates exclude their own ID. Two concurrent writers cannot book the same slot. Practitioner profile and working hours commit or roll back together on the same connection. Administrative staff writes now also resolve the caller and retain the last-credentialed-admin checks inside an IMMEDIATE transaction; credential hashing, audit writes, and session invalidation remain native.

## Command and role matrix

| Command | Allowed caller |
| --- | --- |
| `initialize_database` | Startup/recovery gate, without a session; no clinic data returned; debug-only demo gate |
| `patients_find`, `patients_search`, `patients_duplicates`, `patients_recent` | Any active signed-in admin, doctor or receptionist |
| `patients_save`, `patients_archive` | Any active signed-in admin, doctor or receptionist |
| `appointments_list`, `appointments_search`, `appointments_by_patient`, `appointments_save` | Any active signed-in admin, doctor or receptionist |
| `practitioners_list`, `practitioners_find`, `practitioners_save` | Any active signed-in admin, doctor or receptionist |
| `settings_get` | Any active signed-in admin, doctor or receptionist |
| `settings_save` | Admin only |
| `staff_list`, `staff_find` | Admin only; safe staff fields, never password hashes |
| `admin_create_staff`, `admin_update_staff`, `admin_set_staff_access` | Admin only |
| `admin_create_staff_credentials`, `admin_reset_staff_password` | Admin only |
| `reset_local_database` | Saved admin session for a healthy database; unauthenticated recovery only for structurally invalid/incompatible databases; marker and operational failures refuse reset |
| Existing backup, restore, export and Danger Zone commands | Existing admin and confirmation checks retained |
| Existing auth/profile commands | Existing onboarding, credentials, saved-session and current-password checks retained |

Caller review: only `src/pages/Clinic/Staff.tsx`, behind `RequireAdmin`, uses `staffService`; the staff service's find/list calls are also administrative. No doctor or receptionist screen needs staff data, so no reduced staff endpoint was added. Scheduling uses practitioner profiles, not staff accounts.

## Validation and compatibility decisions

- Native validation covers required text, sex/status/search-mode enums, real calendar dates, birth dates not in the future, canonical UTC appointment timestamps with end after start, working-hour `HH:mm` ranges, unique weekdays 0–6, at least one enabled day, and settings ranges (5–480 minutes, 1–365 days).
- Text limits: 200 characters for names/specialties and entity references, 100 for phone input, 1,000 for addresses/reasons, 10,000 for existing general notes, and 500 for searches. These constrain new writes; existing longer records are not rewritten during upgrade. Staff usernames/passwords retain their existing policy.
- Native patient phone normalization matches the existing Egypt-default policy, including Arabic-Indic/Persian digits, separators, international prefixes, and malformed-character rejection. Legacy phone values remain unchanged; duplicate matching normalizes both old and new values. Duplicate-phone and outside-working-hours confirmations remain feature-service/UI behavior, not hard database constraints.
- Patient searches preserve name/phone/ID modes, case-insensitive sorting, the 100-row limit, active-only matching and recent results, and archived-record find/history access. Appointment searches retain descending time order and the 20-row limit. Archived patients cannot receive new appointments; their existing appointments remain editable.
- New clinic entity timestamps retain JavaScript ISO UTC format with milliseconds. Existing auth/staff epoch-string timestamps are retained. New patient/practitioner/appointment IDs are opaque random hexadecimal text generated natively; existing IDs remain intact and searchable. New staff IDs retain the `staff-` prefix with a random suffix to avoid timestamp collisions.
- Native errors use stable codes. The frontend maps shared data codes to English/Arabic messages, preserves existing staff codes and their localized mapper, and maps `APPOINTMENT_CONFLICT` to the existing appointment-conflict message. Unexpected invocation/initialization failures use a localized unavailable message.
- Healthy reset is independently verified against database integrity and migration/schema state before requiring a saved admin. Missing/incomplete/unsupported history and structural corruption remain recoverable without signing in. Lock, I/O, access and other operational errors never become permission to move a healthy database. Reset still preserves database/sidecars as safety copies using the existing rollback/marker protocol.

## Files changed

- Native lifecycle: `src-tauri/src/database.rs`, `src-tauri/src/demo.sql`, and focused wiring/connection/recovery changes in `src-tauri/src/lib.rs`.
- Native data and tests: `src-tauri/src/data/{mod,patients,appointments,practitioners,settings,staff,tests}.rs`. Existing Rust tests remain intact.
- Dependency/capability cleanup: `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `package.json`, `package-lock.json`.
- Frontend boundary: `src/lib/database/{client,nativeClient,seedDemoData}.ts`, the five `src/features/*/data/sqlite*Repository.ts` implementations, `src/lib/database/seedDemoData.test.mjs`, and `src/pages/Clinic/Appointments.tsx`.
- English/Arabic dictionaries: `src/locales/{en,ar}/common.json` (the only locales in this repository).
- Cleanup: `src/App.tsx`; removed page files `Calendar.tsx`, `Charts/{BarChart,LineChart}.tsx`, `Forms/FormElements.tsx`, `OtherPage/Blank.tsx`, `Tables/BasicTables.tsx`, and `UiElements/{Alerts,Avatars,Badges,Buttons,Images,Videos}.tsx`. Shared components remain. No navigation links to the removed routes remain.
- Windows-compatible test discovery: `scripts/run-tests.mjs` and the `npm test` script.
- Documentation: `README.md`, `docs/PROJECT_RULES.md`, `docs/architecture.md`, tasks 02, 07 (both release documents), 08, and this task.

## Verification

All checks below were actually run against the final code; no build or application launch was used.

| Check | Actual result |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Passed: 70 tests, 0 failures; existing 51 tests retained, 19 added (2 in the follow-up review). Main/doc-test harnesses contained 0 tests and passed. |
| `npx tsc --noEmit -p tsconfig.app.json` | Passed, exit 0. |
| `npm run lint` | Passed, exit 0: 0 errors and the same 5 existing Fast Refresh warnings in LanguageContext (2), SidebarContext, ThemeContext and AuthProvider. |
| `npm test` | Passed: all 49 frontend tests, 0 failures (1 added in the follow-up review). The four obsolete query-seeding tests were replaced by native coverage; the frontend development-opt-in test remains. |
| `git diff --check` and staged/complete-change whitespace checks | Passed. |
| Bridge/permission search below | No matches. |
| Frontend query-statement search below | No matches. |
| Removed-route exact-string scan under `src` | No links or registrations for any of the 12 removed paths. |
| Migration preservation | All four migration files matched `fc30cc5` bytes exactly, including line endings. |
| Lockfile review | No new package versions in Cargo.lock (74 unused packages removed); npm removed only the bridge package, with no added packages or changes to other package entries. |

Searches performed (ripgrep exit 1 means no matches):

```text
rg -n 'plugin[-_]sql|sql:' src src-tauri/src src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/capabilities package.json package-lock.json
rg -n '\b(SELECT|INSERT INTO|UPDATE .+ SET|DELETE FROM|PRAGMA|BEGIN|COMMIT|ROLLBACK|CREATE TABLE)\b' src
```

Rust coverage includes fresh and v0.1.5-style databases, partial upgrades, unchanged migration rows/data and accepted backups; checksum/description mismatch, failed/gapped/newer history, atomic migration rollback, marker refusal and no fresh file creation; every new/moved clinic command with absent, expired, deactivated and uncredentialed sessions; doctor/receptionist administrative refusals and allowed clinic actions; overlap, touching/cancelled/self-update and simultaneous writers; practitioner rollback after an injected mid-write failure; per-connection foreign keys/timeouts; patient search modes, sorting/limits, archive, native normalization/duplicate lookup, date/enum/length/settings validation; safe staff results, credential errors and last-admin guards; default settings and demo seed gating/idempotence/rollback; healthy reset authorization and operational-failure refusal.

## Follow-up review fixes

- **Migration line endings:** Git for Windows can check migrations out with CRLF, so a CI installer and a local build may record different SHA-384 values for the same migration. Initialization and restore validation now accept exactly the LF and CRLF forms of each known migration; any other checksum still fails closed. New history rows record the LF form. The published v0.1.5 installer itself was not inspected.
- **Blank optional patient fields:** the form sends an empty date of birth when the field is left blank. It is now treated as not provided in both the frontend and Rust instead of being refused as an invalid date.
- **Conflict message:** booking from the patient details page now shows the localized appointment-conflict message instead of the raw code.

## Known limitations and incomplete work

- Manual desktop/installer smoke testing was deliberately not performed. No app launch, web/Tauri/installer build, version bump, push, tag or release was performed. Tests used temporary databases only; the actual clinic application-data directory was never opened or changed. `.mece/` was left untouched and uncommitted.
- Someone with direct access to the database file can read or change it, including roles and sessions. The native boundary protects application IPC, not the operating-system account or disk. Existing general notes are visible to every signed-in role. Private clinical notes were added later in [task 10](10-private-clinical-notes.md); reports and printing were not implemented.
- v0.1.5 is published at [the existing GitHub release](https://github.com/YOSSEF-WEAL/eyadabox/releases/tag/v0.1.5). Publication is not a claim that manual clinic testing passed.
- Upgrade compatibility is verified with a temporary v0.1.5-style database and migration history, not a real clinic database. Existing data is preserved; new input limits may require shortening an unusually long legacy field when editing it.
- No implementation blocker is known. The manual checklist below remains unexecuted.

## Manual smoke-test checklist — disposable data only

Use a disposable Windows test account or VM with a separate test installation and test data. Take a copy/snapshot first. Do not point these checks at the real clinic workspace. Building or launching the app requires a separate explicit instruction; neither was done for this task.

- [ ] Upgrade: install published v0.1.5 in the disposable environment, create representative staff, patients, practitioners, working hours and appointments, sign in, and create a backup. Upgrade to a separately authorized test build; verify all records, settings, IDs and timestamps survive and migrations 1–4 are not rerun.
- [ ] Pending restore: schedule restoring a disposable backup, restart, and verify the restored records appear before auth/clinic queries run. Confirm failed restore/initialization shows recovery, and an incomplete-recovery marker never creates a fresh database.
- [ ] Fresh onboarding: start with a separate empty disposable workspace; verify empty clinic settings, no demo data, first-admin setup, username/password validation and sign-in. Confirm a normal development run has no samples; explicit development opt-in creates the known samples once, while a release test build cannot seed through IPC.
- [ ] Persistence: close and reopen with a valid saved session; verify identity and configured expiry. Sign out and confirm stale screens/IPC cannot use it; separately test expired sessions and deactivated staff. Verify passwords/hashes never appear in command results.
- [ ] Admin: read/edit clinic settings, create/list/find/edit staff, provision and reset credentials, change roles, deactivate a user, and verify the last active credentialed admin cannot be removed. Confirm staff errors are localized in English and Arabic.
- [ ] Doctor and receptionist: read settings and use patients, appointments and practitioners. Verify staff list/find/write, settings write, backups/restore/export and Danger Zone are refused even by direct invokes; no role/actor supplied by the frontend can change that result.
- [ ] Patients: create/edit with ASCII and Arabic-digit phone input, search by name/phone/ID, confirm duplicate warning and explicit acknowledgement, exercise recent-list limits/order, archive a patient, retain historical lookup, and reject new appointments for archived patients.
- [ ] Practitioners: create/edit profiles and a weekly schedule; verify weekday uniqueness/time validation, working-hours persistence, and preservation of profile and hours after a refused save.
- [ ] Appointments: create/edit in calendar/list, filter/search/history, reject overlap, permit touching boundaries and cancelled entries, permit a self-update, and confirm outside-hours acknowledgement. Check localized conflict messages and unchanged timestamps after restarting.
- [ ] Backups: create/list/export/import a disposable backup; confirm native dialogs, cancellation, validation, protected paths, consistent WAL snapshots and retained current data. Verify doctors/receptionists cannot invoke these operations.
- [ ] Restore: restore the disposable backup with the exact confirmation, verify the safety copy and restart, and re-check sessions, settings and clinic records. Test corrupt, checksum-mismatched and newer-schema candidates without replacing the live test database.
- [ ] Danger Zone: on independent disposable copies, exercise each cleanup and factory reset, exact confirmation, audit/safety backups and retained expected data. Direct recovery-reset invokes against a healthy database must fail without a saved admin session. On a separate corrupt test database, confirm recovery reset preserves originals and returns to onboarding; an incomplete rollback must keep the recovery marker.
- [ ] UI cleanup: verify sidebar/global navigation has no removed demo links and the removed paths reach the fallback page. Check English, Arabic RTL and dark mode for error/recovery messages.
