# EyadaBox — Clinic Desk

![EyadaBox](public/eyadabox-logo-en.png)

Clinic Desk is an offline-first desktop workspace for small clinics. It keeps the front-desk workflow focused on patients, appointments, practitioners, and local clinic operations—without requiring a cloud account or a remote database.

Arabic and English interfaces are supported. The product uses the Arabic EyadaBox mark whenever the application language is Arabic and the English mark for all other supported interface languages.

> Current version: v0.3.0. See the [changelog](CHANGELOG.md). Development continues; publication does not establish that manual clinic testing has passed.

## Download for clinics

**Current release:** [EyadaBox Clinic Desk v0.3.0](https://github.com/YOSSEF-WEAL/eyadabox/releases/tag/v0.3.0)

**Direct download:** [Clinic.Desk_0.3.0_x64-setup.exe](https://github.com/YOSSEF-WEAL/eyadabox/releases/download/v0.3.0/Clinic.Desk_0.3.0_x64-setup.exe)

The release page also lists the installer under its assets. Manual clinic workflow and disposable-data smoke testing remain outstanding.

### Client requirements

| Requirement | What the clinic needs |
| --- | --- |
| Operating system | Windows 10 version 1803 or later, 64-bit; or Windows 11, 64-bit |
| Internet during installation | Not required. The installer embeds the Microsoft WebView2 offline runtime. |
| Extra software | None. The clinic does **not** need Node.js, npm, Rust, Visual Studio Build Tools, Java, .NET SDK, or a separate SQLite installation. |
| Local permissions | Permission to install a normal Windows application for the current user. An administrator may be needed only if the device policy requires it. |
| Storage | Space for the application, its local database, and clinic backups. |

Windows 7, Windows 8/8.1, and 32-bit Windows are not supported release targets. Clinic Desk uses the Windows WebView2 platform, which is part of Windows 11 and modern Windows 10 installations; embedding the offline installer also covers devices where it is missing. [Tauri Windows installer guidance](https://v2.tauri.app/distribute/windows-installer/) and [Microsoft’s WebView2 documentation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) describe these deployment options.

## What is implemented

- Local first-run onboarding for the initial clinic administrator.
- Native local sign-in with persistent, expiring local sessions and role-aware access.
- Administrator credential provisioning/reset for clinic staff, plus a self-service profile password change; passwords are hashed in Rust and never returned to React.
- Patient registration, search by name, phone, or internal ID, editing, profile history, and archive protection, with phone normalization and duplicate-phone warnings that never silently merge records.
- Appointment calendar and list views, practitioner filtering, editing, conflict prevention, outside-working-hours confirmation, and global patient/appointment search.
- Practitioner profiles and weekly working hours.
- Practitioner time off, a waiting queue, and repeated appointments.
- Visit records with printable prescriptions, medical profiles, measurements, attachments, and structured records for 16 specialties, for doctors and administrators.
- Billing for administrators and reception: price list, invoices, part payments, printable receipts, daily collection and amounts owed.
- Encrypted confidential notes, administrator reports, and printing.
- Automatic local backups while the app is open and before database upgrades.
- Clinic settings organized into clinic, updates, backups, and Danger Zone tabs.
- Native app-update checks with download-and-restart support for published signed releases.
- Admin-only local backup, restore, CSV export, backup export/import to a user-chosen file through native dialogs, data-cleanup, and factory-reset controls with safety backups and audit events.
- Focused appointment notifications for overdue, today, and upcoming appointments.
- SQLite persistence in the operating-system application-data directory when running as the desktop app. Demo clinic records are seeded only in an explicit development build (`VITE_SEED_DEMO_DATA=true`), never on a normal clinic launch.
- Bilingual Arabic/English UI with RTL support.

## Product principles

- **Offline by default** — no cloud service, remote database, or telemetry is required.
- **Simple for reception** — common actions stay close to the calendar and patient record.
- **Safe local access** — passwords are processed in Rust with Argon2id; React never receives a password hash.
- **Clear boundaries** — UI components call feature services, while database and native behavior remain behind typed feature APIs.

## Technology

| Layer | Technology |
| --- | --- |
| Interface | React 19, TypeScript, Vite, Tailwind CSS v4 |
| Desktop runtime | Tauri 2 and Rust |
| Local data | SQLite with migrations |
| Localization | i18next with Arabic RTL and English |
| Authentication | Native Tauri commands, Argon2id, persisted expiring session |

## First-run experience

1. Install and open the desktop application.
2. Clinic Desk opens the setup screen on a fresh device.
3. Create the first local administrator account.
4. Sign in to reach the clinic workspace.

Sessions remain available on the device until their configured expiry date. There is no public sign-up flow or cloud recovery flow in the current release scope.

## Development

### Prerequisites

- Node.js `20.19+` or `22.12+`
- npm
- Rust stable toolchain and the Windows C++ build prerequisites for Tauri development

These are development requirements only; they are never required on a clinic computer that installs the released Windows installer.

### Run the browser interface

```bash
npm install
npm run dev
```

The browser runtime is useful for UI development. Secure local authentication intentionally requires the installed Tauri desktop runtime, so browser mode displays a native-runtime notice instead of simulating a sign-in.

### Run the desktop development app

```bash
npm run tauri:dev
```

The desktop runtime creates and uses its SQLite database in the operating-system application-data directory.

### Build a local Windows installer

Close Clinic Desk first, then run:

```powershell
.\scripts\build-local.ps1
```

If you explicitly want the script to close the local test app before building, use:

```powershell
.\scripts\build-local.ps1 -StopRunningApp
```

The script writes an offline x64 NSIS installer under `src-tauri/target/release/bundle/nsis/`. It intentionally skips updater-signature artifacts; use the tagged GitHub Release workflow for a publishable, signed update.

## Project structure

```text
src/
  features/        Domain types, validation, repositories, and services
  pages/Clinic/    Clinic routes and screens
  components/      Reusable UI and feature components
  locales/         Arabic and English translations
  lib/             Runtime and database helpers
src-tauri/
  migrations/      SQLite schema migrations
  src/             Tauri commands and native authentication
docs/
  tasks/           Product decisions and implementation records
```

## Documentation

- [Architecture](docs/architecture.md)
- [Project rules](docs/PROJECT_RULES.md)
- [Database and migrations](docs/tasks/02-database-and-migrations.md)
- [Local authentication and onboarding](docs/tasks/08-local-auth-and-onboarding.md)
- [Windows release and installation](docs/tasks/07-windows-release-and-installation.md)

## Release policy

The debug executable is for local development only and must not be shared with clinics. A user-facing Windows installer is produced only from an explicitly requested, reviewed Tauri release build. Published versions are at the release link above. See the [release guide](docs/tasks/07-windows-release-and-installation.md) for the distribution path and validation checklist.

## License and template attribution

Clinic Desk is built from the TailAdmin React template. Preserve any upstream license notices that apply to the template and its bundled assets.
