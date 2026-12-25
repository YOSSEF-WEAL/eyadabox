# Task 12 — Appointment periods and joined labels

Implemented on `codex/appointment-ranges`, branched from the requested clean tracked tip `151646b` of `codex/reports-and-printing`. `.mece/` was already untracked and was left untouched.

## Native API and limits

- `appointments_range(from, to, practitionerId?)` resolves the persisted session for every call. Admin, doctor and receptionist have the same access. It selects appointment starts in the half-open UTC interval `[from,to)`, optionally for one practitioner, ordered by start and ID. There is no row cap or pagination that could silently omit events.
- The range must use canonical `YYYY-MM-DDTHH:mm:ss.sssZ` UTC instants, with valid dates and `from < to`, and span at most **380 elapsed UTC days**. This covers a leap year plus up to twelve calendar padding days and offset changes. Equal/reversed, malformed or oversized ranges and blank/oversized practitioner IDs return `DATA_INVALID`. An unknown nonblank practitioner filter yields an empty result. Missing/expired/deactivated sessions return `DATA_UNAUTHENTICATED`; database failures return `DATA_UNAVAILABLE`. The existing native client supplies localized messages for these codes.
- Every range row joins patient name, phone and `archivedAt`, plus practitioner name and `isActive`, in **one SQL statement**. Neither archived patients nor inactive practitioners are filtered out. The projection contains **no patient, appointment or confidential note fields**. Parameters are bound; SQL fragments depend only on whether the optional filter exists. The filtered statement can use the existing `(practitioner_id,starts_at)` index.
- `appointments_dashboard(from,to)` validates the same interval and reads today's joined rows, the next five joined appointments, and a native patient registration `count(*)` in one read transaction. Session resolution/expired-session cleanup happens before that transaction. Registration membership is `created_at >= from AND created_at < to`, including archives, with no search limit. Today's metrics retain their existing meanings: exclude cancellations from the visit total; count arrived and completed separately.
- The dashboard preview starts at **local today's midnight**, includes earlier appointments today, excludes only `cancelled` and `completed`, sorts by start/ID and returns at most **five**. It has **no future horizon**, so an appointment years away can still appear. Arrived and no-show appointments retain their previous eligibility for this preview.
- `appointments_notifications(through)` accepts a canonical inclusive UTC upper bound and selects only `scheduled` and `confirmed`, with **no lower bound and no row cap**. Old overdue appointments are retained. The UI classifies overdue first, then remaining appointments today, then those within the next 24 elapsed hours inclusive. The upper bound is the later of today's exclusive end minus one millisecond and `now + 24h`; this also covers the end of a 25-hour local day. The full list supplies the real unread count; no displayed-list cap was added.
- `appointments_find(id)` loads an exact appointment for editing, including its existing editable general notes. The exact patient is fetched by the returned appointment's patient ID, so edit selection does not depend on directory search. PatientPicker's own search/recent behavior is unchanged. Add-from-patient links also resolve the specific patient by ID before opening the form.
- The unused unrestricted `appointments_list` command, native core, frontend repository method and service method were removed. Search and complete per-patient history remain available for their existing uses. Existing session tests now exercise the exact-ID read instead of the removed list.

No dependencies, lockfiles, schema, migrations 0001–0005, indexes, versions or release configuration changed. No new index is proposed, so no index decision is required.

## Screen and printing behavior

The calendar loads the range supplied by FullCalendar `datesSet`, including padding, rather than deriving an arbitrary month on the page. Its instance stays mounted during initial loading, navigation and save refreshes; loading text does not replace the calendar. Saving invalidates pending work and reloads the current range through an effect. A latest-request guard ignores outdated success, failure and completion callbacks, including after cleanup/unmount. The preceding loaded rows remain available while the next period loads; the list states the **loaded** interval as calendar dates, ending on the last day shown, alongside the loading indicator. Practitioner and status filters continue to apply to the loaded period. A failed reload shows the localized error and retains the preceding loaded interval.

Dashboard and notifications consume joined labels directly rather than `patientService.search("")`. Browser demo adapters provide the same projections and rules without relying on capped directory search; the demo patient repository counts its own complete storage.

Local-day boundaries reuse the reports helper's separately constructed local calendar midnights. FullCalendar's supplied exclusive boundaries are converted to canonical UTC without adding fixed 24-hour days. The configured week start is the shared Saturday constant.

Schedule printing passes the selected local day's bounds and optional practitioner directly to `appointments_range`. It makes **no per-patient lookups**, does not load all historical appointments and does not apply the on-screen status filter. Joined labels for each printed row come from one statement; clinic settings and the optional practitioner heading still use separate reads. Explicit print DTO projection remains in place, including when a source unexpectedly supplies extra note fields. Patient-summary printing still uses its complete per-patient history and explicit safe projection. The print layout/lifecycle is unchanged.

Arabic and British English use the locale modules already bundled with `@fullcalendar/react`. They drive title/month names, weekday names, formatted times and more-link text. Direction follows LanguageContext, event content inherits it instead of forcing LTR, and the calendar no longer remounts on direction changes. Year/Month/Week/Day labels use `t()` and keys in both English and Arabic, with single-brace placeholders for the displayed interval. The selector chevron is an SVG file exported from the icons barrel.

## Synthetic query measurements

Measured with `cargo test --manifest-path src-tauri/Cargo.toml measure_joined_ranges_on_fifty_thousand_appointments -- --nocapture` on this Windows machine. SQLite **3.46.0**, Rust test/debug profile, a newly initialized **temporary file database**, **5,000 patients**, **50,000 appointments**, two practitioners, appointments distributed over 365 dates in 2024. No real app-data directory was opened. The fixture verifies both row counts and removes its database after the test.

Each case has one untimed warm-up; the table reports subsequent warm-cache samples. Timings include persisted-session resolution, validation, SQL execution and mapping into Rust structs, and exclude fixture creation, Tauri IPC/JSON serialization, React rendering and printing. They are development measurements, not an end-to-end latency guarantee.

| Query | Returned rows | Samples | Median | p95 |
| --- | ---: | ---: | ---: | ---: |
| One day, all practitioners | 137 | 30 | 12.230 ms | 12.665 ms |
| One day, one practitioner | 69 | 30 | 0.621 ms | 0.662 ms |
| Full leap-year interval | 50,000 | 5 | 321.368 ms | 339.596 ms |

The test also prints `EXPLAIN QUERY PLAN` for the actual statements:

```text
All-practitioner day/year:
SCAN a USING INDEX idx_appointments_patient_starts_at
SEARCH p USING INDEX sqlite_autoindex_patients_1 (id=?)
SEARCH r USING INDEX sqlite_autoindex_practitioners_1 (id=?)
USE TEMP B-TREE FOR ORDER BY

Practitioner-filtered day:
SEARCH r USING INDEX sqlite_autoindex_practitioners_1 (id=?)
SEARCH a USING INDEX idx_appointments_practitioner_starts_at
  (practitioner_id=? AND starts_at>? AND starts_at<?)
SEARCH p USING INDEX sqlite_autoindex_patients_1 (id=?)
USE TEMP B-TREE FOR LAST TERM OF ORDER BY
```

The all-practitioner statement still scans appointment history internally because the existing indexes have other leading columns. It returns only the requested period. These timings did not justify a schema change for this task. A much larger installation may warrant separately measuring an index proposal; none was added. Notifications deliberately remain uncapped and can grow with unresolved overdue work; changing that behavior needs a product decision rather than dropping old items silently.

## Validation actually run

Final Rust, TypeScript, lint and Node checks were run in parallel on the final code:

| Check | Result |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **97 passed**, 0 failed/ignored (89 baseline + 8 new); main/doc harnesses passed with 0 tests. |
| `npx tsc --noEmit -p tsconfig.app.json` | Passed, exit 0. |
| `npm run lint` | Passed, **0 errors, 5 existing warnings** (LanguageContext twice, SidebarContext, ThemeContext, AuthProvider). |
| `npm test` | **76 passed**, 0 failed/skipped (67 baseline + 9 new). |
| `git diff --check`, protected-file comparison and removed-API search | Passed; manifests/lockfiles/migrations unchanged from `151646b`; no remaining source references to `appointments_list` or `appointmentService.list()`. |

Eight new Rust tests cover all three allowed roles; saved-session expiry, sign-out and deactivation after priming the cache; half-open ranges and DST bounds; optional practitioner filters; archived/inactive joined labels; exact-ID editing reads; every patient label and native registration counts beyond 100; invalid/canonical/oversized periods; dashboard statuses and far-future five-row preview; old overdue items, active statuses and inclusive notification upper bound; note-free serialization; and the synthetic timing fixture. Nine new Node tests cover local/DST/visible year ranges, metrics, notification priorities/bounds (including a 25-hour day), bundled locale/configuration checks and stale success/failure/unmount behavior. Existing print tests were updated to verify joined labels for 125 patients, zero patient lookups, parameter forwarding and exclusion of unexpected note fields.

## Manual checklist — not executed

No app was launched and no build/packaging command was run. Calendar visuals, actual WebView2 behavior, rendered view persistence and print preview/output were **not visually verified in this task**. Automated locale and stale-response checks do not replace those runtime checks. Use only a disposable database after a separately authorized launch:

- [ ] As admin, doctor and receptionist, browse day/week/month/year, rapidly navigate with delayed responses, then switch views. The newest result must win; the calendar must remain visible and retain its chosen view/date.
- [ ] Confirm Saturday-start weeks, the loaded interval and its last day, padding-day rows, practitioner/status filters, empty periods, failure feedback and preserved previous results during loading.
- [ ] Create/edit an appointment, including an archived patient and a patient alphabetically outside the first 100. Verify the picker starts with the correct patient and general notes, saving refreshes the current period, and normal picker search/recent results still work. Test add-from-patient links too. Existing active-practitioner scheduling validation remains in force.
- [ ] With more than 100 registrations today, reconcile the dashboard count. Check each appointment status, local midnight, 23-/25-hour days and a next appointment several years away.
- [ ] Check old overdue notifications, today's remaining items, exact next-24-hour boundaries, unread persistence and a list over 100 items. No old overdue rows should disappear.
- [ ] In Arabic and English, check calendar title, month/weekday names, event/slot times, localized `+N more` links, view selector, arrow directions and RTL reading order. Switch language while viewing a different year/view; verify view/date persistence in both light and dark themes.
- [ ] Print a selected day for all/one practitioner with archived/inactive history and over 100 patients. Verify correct names/phones, only the chosen day/filter, and all statuses regardless of screen filters. Populate general and confidential note fields with distinctive text and verify none reaches the document. Exercise cancel/print cleanup and patient-summary printing as before.
- [ ] Sign out, expire the session or deactivate the account while open; verify native reads fail closed with localized UI errors.

No pending decision is required. Larger-data indexing, notification pagination and physical/runtime verification remain outside this completed implementation scope.

## Review follow-up

The review rendered the calendar in headless Edge against the Vite dev server with mocked native commands and fabricated data (no build, no Tauri process, no database). It covered Arabic and English month, week and year views, rapid navigation with a slow first response, a failed load and recovery, switching language on an open view, and notification links. It fixed:

- **Notification links open the appointment's day.** The list no longer holds every appointment ever, so an old overdue item was not visible after following its notification to the current month. The link is now `/appointments?date=YYYY-MM-DD`, which opens the day view; invalid dates are ignored.
- **Month events stay inside their day.** They overflowed into the next cell and hid names, with a duplicate marker beside each one. The patient name now has the full width, with the time below it.
- **Time labels.** Week and day axis labels were cut off ("12" read as "1"). Times always include minutes, and the Arabic calendar uses the same `ar-EG` digits as the lists and printouts.
- **Loaded period** is shown as dates ending on the last visible day, rather than midnight timestamps with an "end excluded" note.
- **Add from a patient link** still opens the form when that patient is archived or no longer exists, with no patient preselected.

Not covered: the packaged app, WebView2, and a real database behind these screens.

## Changed files by area

- Native: `src-tauri/src/data/appointment_reads.rs`, `appointment_reads/tests.rs`, `appointments.rs`, `data/mod.rs`, `data/tests.rs`, `src-tauri/src/lib.rs`.
- Typed feature APIs/demo: appointments `domain/types.ts`, `domain/periods.ts`, `domain/latestRequest.ts`, both new domain test files, `data/appointmentRepository.ts`, `data/sqliteAppointmentRepository.ts`, `data/browserAppointmentRepository.ts`, `services/appointmentService.ts`, its existing test fixture, `index.ts`; patients `data/browserPatientRepository.ts`; reports `domain/dateRange.ts` shared-week comment.
- Screens and localization: `src/pages/Clinic/Appointments.tsx`, `Dashboard.tsx`, `src/components/header/NotificationDropdown.tsx`, `src/components/appointments/ClinicAppointmentsCalendar.tsx`, calendar `CalendarViewSelect.tsx`, `CalendarEventItem.tsx`, `types.ts`, `src/icons/calendar-view-chevron.svg`, `src/icons/index.ts`, both `src/locales/{en,ar}/common.json` files.
- Printing: `src/features/printing/services/printingService.ts` and its tests. Print DTOs, print CSS and document components remain unchanged.
- Documentation: this task, `docs/README.md` and `docs/architecture.md`.
