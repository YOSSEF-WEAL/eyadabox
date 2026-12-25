# 11 — Clinic reports and printing

## Scope and starting point

Started from the verified clean tracked tip `41c3f13` of `codex/native-data-access`, then created `codex/reports-and-printing`. The untracked `.mece/` directory is user-owned and was not changed or committed. No app launch, web/Tauri/installer/release build, real app-data access, push, merge, tag, version bump or publication was performed. No dependencies, migrations or indexes were added or changed.

## Permissions and architecture

- `/reports` is inside the existing `RequireAdmin` route guard. The sidebar shows Staff, Settings and Reports only to administrators; route guards and native permissions remain in force.
- `reports_load` is a thin command over `data::reports::load(Connection, saved-session cache, input)`. It resolves the saved, unexpired session and requires an active credentialed administrator on every call. The frontend sends day intervals and an optional practitioner ID, never a role or actor ID.
- Session resolution/expired-session cleanup precedes a read transaction. All appointment aggregates, registered-patient counts and practitioner labels are then read from that single consistent snapshot. SQL uses bound filters/boundaries; JSON-encoded day boundaries are also bound. No query bridge or frontend query text was added.
- The frontend follows `src/features/reports/{domain,data,services}` with `invokeData`. Results carry the filter/range that produced them. The page hides mismatched results immediately, cancels obsolete effect callbacks and rejects late responses after a newer request. Refresh, loading, error and empty states are provided.
- Daily schedule and patient summary printing are available to every signed-in role through the existing appointment, patient, practitioner and settings commands. Printing adds no separate native command or role exception.
- The existing `practitioners_list` command now accepts optional `includeInactive` (default false), still requiring a saved session. The added `listIncludingInactive()` service method is used for historical labels in printouts; existing active-only scheduling/editor behavior is preserved.
- Header search was checked: it links only to patient profiles and appointment results. User-menu destinations are `/profile`; its Account settings entry is personal profile settings, not clinic `/settings`. Neither exposes Staff, clinic Settings or Reports links, so no header changes were necessary.

## Metric definitions (also shown in the UI and printed report)

| Metric | Definition |
| --- | --- |
| Range membership | Appointment `starts_at` in `[from, to)`. The UI From and To dates are inclusive; `to` is local midnight following the final selected date. |
| Total/status counts | All appointments starting in the range, with scheduled, confirmed, arrived, completed, no-show and cancelled counted separately. |
| Completion rate | `completed / (completed + no_show)` |
| No-show rate | `no_show / (completed + no_show)` |
| Cancellation rate | `cancelled / all appointments in the range` |
| Zero denominator | Display `—`, never an invented 0% or NaN. A real zero numerator with a positive denominator displays 0%. |
| Per-day breakdown | Counts for each local civil day, including zero-count days; never UTC-date grouping. |
| Practitioner breakdown | Historical practitioner identity and status counts for appointments in the range, including inactive practitioners. |
| Registered patients | Patients whose `created_at` is in the same `[from, to)` range, including archived patients. Always clinic-wide; unaffected by the practitioner filter. |

Cancelled appointments remain in total appointments and cancellation rate. Scheduled/confirmed/arrived/cancelled appointments are excluded from the completion/no-show denominator. Archiving a patient or deactivating a practitioner never removes their historical counts. Unknown practitioner filters are refused rather than labelled as All practitioners.

## Date ranges and limits

- Presets cover today, the whole current week, the whole current month, or an inclusive custom range. Future dates in the current week/month remain part of those full-period presets.
- The calendar has no explicit week-start setting. Reports use **Saturday**; this choice is stated in the filter help and has a test. Existing calendar behavior was not changed.
- Maximum: **366 local dates**. Dates must be valid and ordered. Each midnight is constructed separately in the computer's local timezone; adding a fixed 24 hours would be wrong across DST. The frontend sends each local date's UTC start and exclusive end.
- Rust validates 1–366 bins, canonical UTC timestamps, positive ordered intervals, exact contiguity, consecutive valid date labels, and bounded durations (at most 48 hours per bin and 367 elapsed UTC days overall). Those defensive bounds allow DST and non-hour offset changes; they are not a substitute for the frontend's local-calendar construction. Historically skipped entire civil dates are not supported by this consecutive-positive-day contract.
- Tests cover New York's 23- and 25-hour days, Cairo's midnight DST transition, local/UTC date differences and leap-year ranges. Rust does not group by UTC date or infer timezone rules from the machine running the query.
- Simple tables are used for the six status totals and daily/practitioner breakdowns, avoiding chart readability and printing problems. There is no silent pagination or row cap inside the selected report range. No schema/index change is required.

## Print data and lifecycle

- Report printouts use the currently loaded report object and its own recorded range/practitioner, rather than re-querying aggregates using potentially changed filters. The clinic header is read when preparing the print. Filter controls are disabled while preparing/printing.
- Schedule printouts choose one local day and an optional practitioner. They include start/end time, patient name, phone, practitioner, status and reason, sorted by start time. Cancelled entries are included with their status. Schedule printing is independent of the appointment screen's status filter.
- Patient summaries contain ID, name, phone, date of birth, sex, address, archive state and complete appointment history. Archived patients remain printable. Inactive practitioner names remain resolvable.
- Neither general patient/appointment notes nor confidential clinical notes enter the print DTOs. The printing service explicitly projects allowed fields; it does not spread patient/appointment objects. Print components accept dedicated `PrintJob`, `PrintPatient` and `PrintAppointment` shapes and do not import confidential models or the full patient/appointment models. Report data is aggregate-only. Confidential content is excluded even if its on-screen panel is unlocked.
- Appointment list and patient-history commands have no row limit. Patient search is limited to 100 and excludes archived records, so printing deliberately avoids it and fetches each distinct referenced patient by ID. A missing patient/practitioner or failed lookup aborts the print preparation instead of quietly dropping rows or labels. Tests use 125 patients/history rows to catch accidental truncation.
- A short-lived React portal is mounted directly under `body` only when a complete print payload is ready. Two animation frames allow the layout to commit before calling the browser's `window.print()`. Print CSS hides every other body child, including the app shell and any dialogs, and forces a white background/black text in either theme.
- `afterprint`, normal dialog return (including cancellation), print exceptions and component unmount clear the prepared payload/portal. The dialog helper has tests for printed, cancelled and failed flows. Nothing is cached in storage or written to a PDF.
- A4 portrait, 12 mm margins, logical text alignment, Arabic/English language/direction, clinic name/phone/address and print timestamp are included. Tables repeat headers and request unsplit rows. Print-only fonts use installed system fallbacks. Browser/printer headers and footers remain controlled by the print dialog.
- Ctrl+P without a prepared print document intentionally prints a blank app page, preventing the normal patient screen or confidential panel from being printed accidentally. Use the dedicated Print controls.

## Changed files

- Native: `src-tauri/src/data/reports.rs`, `src-tauri/src/data/reports/tests.rs`, `src-tauri/src/data/mod.rs`, `src-tauri/src/data/practitioners.rs`, and command registration in `src-tauri/src/lib.rs`.
- Reports: `src/features/reports/{domain/{types,dateRange,rates},data/{reportRepository,nativeReportRepository},services/reportService,index}.ts`, date/rate tests, `src/components/reports/ReportContent.tsx`, `src/pages/Clinic/Reports.tsx`, and `src/App.tsx`.
- Printing: `src/features/printing/domain/types.ts`, `src/features/printing/services/{printingService,printDialog}.ts`, their tests, `src/features/printing/index.ts`, `src/components/printing/{PrintDocument,PrintPatientButton,PrintScheduleControls}.tsx`, `src/hooks/useClinicPrint.tsx`, and print rules in `src/index.css`.
- Existing integrations: `src/pages/Clinic/{Appointments,PatientDetails}.tsx`; practitioner repository interface, SQLite/browser implementations and service for the optional historical list.
- UI fixes: `src/components/common/PageBreadCrumb.tsx`, `src/layout/{AppSidebar.tsx,navigation.ts,navigation.test.mjs}`. Breadcrumb Home uses the existing `common.home` translation and an icon from `@/icons`.
- English/Arabic strings: `src/locales/{en,ar}/common.json`, including Reports navigation and print labels. All interpolation uses single braces.
- Docs: this task and `docs/architecture.md`.

## Automated verification

The five required independent checks were actually run in parallel against the final code. No existing tests were removed or weakened.

| Command/check | Actual result |
| --- | --- |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Passed: **89 tests**, 0 failed (81 baseline + 8 new); main/doc-test harnesses also passed with 0 tests. |
| `npx tsc --noEmit -p tsconfig.app.json` | Passed, exit 0. |
| `npm run lint` | Passed, exit 0: **0 errors, 5 existing warnings**, unchanged from baseline (LanguageContext ×2, SidebarContext, ThemeContext, AuthProvider). |
| `npm test` | Passed: **67 tests**, 0 failed (53 baseline + 14 new). |
| `git diff --check` and staged/full-change checks | Passed. |
| Migration/dependency preservation | Migrations 0001–0005 match starting commit bytes. No changes to dependency manifests or lockfiles. |

New Rust tests exercise actual report queries and saved-session authorization, each status, boundary inclusion/exclusion, local/UTC date differences, 23-/25-hour bins, totals versus both breakdowns, archived/inactive data, practitioner filters and clinic-wide registrations, empty results, malformed/discontiguous/oversized input and historical practitioner authorization. New Node tests cover date presets/DST/limits, zero-denominator rates, navigation by role, complete 125-row print projections excluding all note content, and print/cancel/failure cleanup. These are automated checks; no browser, system print dialog or physical print output was exercised.

## Manual print checklist — not executed

Use only a disposable test account/database and a separately authorized app launch. **Printed output was not checked visually.** Pagination, Arabic shaping and the Windows WebView2 print dialog therefore still need visual verification.

- [ ] Admin sees Reports, Staff and Settings; doctor/receptionist see none of those navigation entries and cannot load Reports directly or invoke its native command. Check signed-out, expired and deactivated sessions as well.
- [ ] Today, Saturday-start week, full month, custom 366-day range, rejected 367-day range and reversed/invalid dates. Change filters rapidly with a slow request; only the latest result should appear or be printable.
- [ ] Seed every appointment status, archived patients and an inactive practitioner. Reconcile totals with both breakdowns and confirm the practitioner filter never changes the clinic-wide registration count.
- [ ] Compare local-day totals across DST start/end and appointments near midnight; confirm half-open end boundaries and zero denominators shown as `—`.
- [ ] Print the loaded report; range, practitioner, definitions, counts and rates must match the displayed loaded data. Confirm clinic name, phone, address and print time.
- [ ] As each signed-in role, print a chosen day's schedule for all/one practitioner, including an inactive historical practitioner. Test more than 100 patients and missing-label errors; confirm no silent truncation. Screen status filtering must not alter the printed day.
- [ ] Print an active and an archived patient summary with long appointment history. Verify demographics, all historical rows, readable phones/dates and inactive practitioner names.
- [ ] Put distinctive text in both general note fields and in confidential clinical notes; unlock the confidential panel. Print each supported document and verify no such content appears. Press Ctrl+P on the ordinary page with no prepared job; app data must not print.
- [ ] In English and Arabic RTL, light and dark mode, check A4 preview and a physical printer/PDF selected in the system dialog: black-on-white text, no app chrome/buttons/dialogs, correct reading order, wrapped columns, repeated table headers and rows kept together where page size permits.
- [ ] Cancel and complete printing repeatedly; confirm `#clinic-print-root` and its patient data disappear immediately. Navigate away while preparation is pending and verify no stale printout opens. Check a print failure returns the localized error and removes the payload.
- [ ] Verify existing appointment/patient editing, confidential-notes locking and backup/restore behavior remain intact on disposable data. No real clinic data was used for this task.

## Follow-up review (2026-12-25)

- **Yearly report speed:** the per-day breakdown joined every day to the whole appointments table. On synthetic data a one-year report took about 2.7 s with 20,000 appointments and 6.5 s with 50,000. It now reads the range once and assigns each appointment to its day.
- **Refresh after midnight:** Refresh recalculates the Today, This week and This month dates, so an app left open overnight no longer reports the previous day.
- **Schedule layout:** narrow columns split Arabic words and phone numbers across lines. Words and phone numbers now stay whole, and the schedule no longer repeats its date on every row.
- **Printed pages:** the report, schedule and patient summary were rendered to PDF in headless Edge with fake data, in Arabic (dark theme) and English. A4 size, repeated headers, right-to-left layout and absence of all note text were checked. Ctrl+P without a prepared document is blank.
- **Desktop print dialog:** all three documents were opened in the real print dialog of an isolated development build with fake data, in Arabic. The page waits until the dialog closes, so the content stays available while printing, and the print root is removed afterwards. Only cancelling was exercised.
- **Browser header and footer:** the dialog printed the page title and internal page address, including the patient ID on patient summaries. Page numbers now replace them.
- **Clipped edge:** the dialog cut off the right border of tables and cards. A small inline padding keeps it visible.
- Still unchecked: completing a print job on a physical printer, and printing from an installed release.

## Remaining limitations

- No installer smoke test was run. Physical printing remains unverified.
- Reports use a consistent native snapshot; schedule and patient-summary preparation reuse multiple existing commands and are not one database snapshot. Concurrent edits can change data between those reads; missing references abort printing.
- Schedule preparation loads the existing uncapped appointment list and resolves distinct patients individually. This preserves completeness but may need performance work for unusually large installations; no silent cap was introduced.
- Direct file access and operating-system control remain outside the app's role boundary. Printed demographics/reasons are sensitive clinic data and remain under the user's physical/document-handling responsibility.
