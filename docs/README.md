# Clinic Desktop Application

This directory is the execution plan and durable project record for the clinic management desktop application.

## Product decision

The application is an offline-first Windows 10/11 clinic system. It is installed once per clinic computer, stores clinic data locally in SQLite, and does not require a web server, cloud database, Node.js, or Rust on the customer's machine.

The initial UI languages are English and Arabic. The selected interface language is a local preference only; patient and clinic records are stored once in the language entered by the user.

## MVP modules

1. Application foundation and local database
2. Clinic profile, practitioners, and local staff access
3. Patient directory and patient profile
4. Appointment calendar and daily schedule
5. Settings, app updates, local backup, restore, and admin-only Danger Zone controls

## Task order

| ID | Task | Status |
| --- | --- | --- |
| [00](tasks/00-requirements-and-decisions.md) | Requirements and product decisions | Complete |
| [01](tasks/01-tauri-foundation.md) | Tauri desktop foundation | Implemented — Tauri 2 desktop shell and local debug runtime verified; distributable packaging deferred |
| [02](tasks/02-database-and-migrations.md) | SQLite schema and migrations | Implemented — migrations `0001`–`0004` applied natively; API design retained |
| [03](tasks/03-application-shell.md) | Clinic application shell and navigation | In progress — navigation and clinic dashboard implemented |
| [04](tasks/04-patients.md) | Patient management | In progress — directory, add, edit, profile, archive, and internal-ID/phone search implemented; demo patients exist only in the browser repository |
| [05](tasks/05-appointments.md) | Appointment scheduling | In progress — calendar/list, add, edit, and conflict plus outside-working-hours validation implemented |
| [06](tasks/06-settings-and-backups.md) | Settings, backup, and restore | In progress — clinic details, staff credentials, admin backups, restore, CSV export, native-dialog backup export/import, and Danger Zone implemented; runtime smoke test pending |
| [07](tasks/07-quality-and-release.md) | Quality assurance and Windows release | In progress — focused frontend and Rust tests passed; full desktop verification, installer, and release checks remain pending |
| [08](tasks/08-local-auth-and-onboarding.md) | Local authentication and first-run onboarding | Implemented — onboarding, persistent expiring sessions, role access, admin staff credentials, and profile password change; runtime verification pending user-authorized command |
| [12](tasks/12-appointment-ranges.md) | Appointment ranges and joined labels | Implemented — native period queries, bounded dashboard preview, complete overdue notifications, efficient schedule reads and Arabic calendar locales; runtime visual checklist pending |
| [13](tasks/13-daily-clinic-work.md) | Daily clinic work | Implemented — all five daily-work phases, schema 10, role-checked attachments and native transactional workflows; desktop/manual checklist pending |
| [14](tasks/14-clinic-specialties.md) | Clinic specialties | Implemented — all six phases, schema 13; tried in the running desktop application with fake data; doctor review pending |
| [15](tasks/15-automatic-backups.md) | Automatic backups | Implemented — background copies every 4 hours, 7-day retention, copy before upgrades, administrator warning; tried in the running desktop application with fake data |
| [16](tasks/16-clinic-billing.md) | Clinic billing | Implemented — price list, invoices, payments, receipts, daily collection, schema 14; tried in the running desktop application with fake data; printing on a physical printer pending |
| [17](tasks/17-visits-and-prescriptions.md) | Visits and prescriptions | Implemented — visit record, medicines, repeat, printing, schema 15; tried in the running desktop application with fake data; doctor review and printing on a physical printer pending |
| [18](tasks/18-release-0.3.0.md) | Release plan for 0.3.0 | Approved for publishing — merge order, upgrade check from 0.2.0, steps, and going back |

Each task contains scope, implementation details, dependencies, and acceptance criteria. A task is not marked complete until its acceptance criteria have been verified without running a build unless the user explicitly asks for one.

Read [PROJECT_RULES.md](PROJECT_RULES.md) before changing the project.
