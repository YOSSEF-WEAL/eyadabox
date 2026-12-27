# 18 — Release plan for 0.3.0

Status: approved for publishing on 2026-12-27. The owner asked to publish directly, so the draft step recommended below was not used and `releaseDraft` stays `false`.

## What will be merged

All work since v0.2.0 is one straight line of 18 commits on top of `main` (`9e40435`). Each branch contains the one before it, so one fast-forward brings everything and no conflict is possible.

| Order | Branch | Content | Schema |
| --- | --- | --- | --- |
| 1 | `codex/daily-clinic-work` | Time off, waiting queue, medical profile, repeated appointments, attachments | 6–10 |
| 2 | `codex/clinic-specialties` | 16 specialties, measurements, specialty records | 11–13 |
| 3 | `codex/automatic-backups` | Automatic copies, copy before upgrades | 13 |
| 4 | `codex/clinic-billing` | Prices, invoices, payments, receipts | 14 |
| 5 | `codex/visits-prescriptions` | Visits, prescriptions | 15 |
| 6 | `codex/release-0.3.0` | This plan | 15 |

`codex/native-data-access`, `codex/reports-and-printing` and `codex/appointment-ranges` are already in `main`. The new version is 0.3.0 because the database changes and v0.2.0 cannot open it afterwards. Dependencies, lock files, permissions, updater key and address are unchanged from v0.2.0.

## Checked on 2026-12-27

- All commits are a fast-forward of `main`; a merge in a disposable clone gave exactly the reviewed commit.
- The original v0.2.0 source ran in isolation and created an administrator, 40 patients, 40 appointments, an encrypted note and a backup. The database was then enlarged to 20,040 patients and 100,040 appointments, with the new rows still in the write-ahead log.
- The new version opened it. The automatic copy taken before the upgrade matched the v0.2.0 rows in every table. After the upgrade every existing clinic row was identical, integrity and foreign-key checks passed, the saved session, old password and encrypted note worked, and the ten main pages opened without errors.
- v0.2.0 refuses the upgraded database without changing it. Putting the pre-upgrade copy back let v0.2.0 open it, sign in and read the note.
- The 0.3.0 production build ran with an isolated identity and fake data: first setup, a visit with its prescription, a paid invoice with its receipt, and every main page worked, with no console or content-security errors.
- Rust: 208 tests passed, 1 benchmark skipped. Frontend: 132 passed. Type check and lint have no errors.
- Migrations 1–5 are unchanged from v0.2.0, and backups from schemas 4–15 pass the restore tests.

## Not checked

1. The packaged installer, and the in-app update from an installed v0.2.0.
2. Printing the receipt and prescription on a physical printer.
3. Review of the specialty forms and prescription wording by a doctor.
4. A full disk during the copy before the upgrade. The upgrade needs free space of about the size of the database.

## Main risk: publishing is immediate

Pushing a `v*` tag builds and publishes at once (`releaseDraft: false`), and installed copies then offer the update. A faulty installer would reach clinics before anyone tried it.

Recommendation: change `releaseDraft` to `true` in `.github/workflows/publish-windows.yml` for this release. The installer is then built and signed but clinics are not offered it until the draft is published by hand.

## Steps, each only after approval

1. **Prepare the version** on `codex/release-0.3.0`:
   - `0.3.0` in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`. `package.json` keeps the template's own version, as in earlier releases.
   - `CHANGELOG.md`: rename "Unreleased" to 0.3.0, add the notice below, and join the separate schema lines into one.
   - `README.md`: version, download link, and the new features under "What is implemented". `docs/tasks/07-windows-release-and-installation.md`: version, link and upgrade check.
   - `releaseDraft: true`, if approved.
   - Run all tests, the type check and lint again.
2. **Merge**: `git switch main`, then `git merge --ff-only codex/release-0.3.0`.
3. **Push `main`**. This publishes the source code but no installer.
4. **Tag and push `v0.3.0`**. This starts the build on GitHub.
5. **Try the draft installer** on a computer or Windows account without real clinic data:
   - install v0.2.0, add test data, then install 0.3.0 over it and check the data and the "before upgrade" copy;
   - print one receipt and one prescription;
   - open `latest.json` in the draft and check that it names 0.3.0 and a `/download/v0.3.0/` address.
6. **Publish the draft**. Clinics are offered the update from this moment.
7. **Check the in-app update** from an installed v0.2.0 on the test computer before announcing it.

If step 5 fails, delete the draft and tag, fix, and repeat. No clinic is affected.

## Notice for clinics

> **Before updating:** create a backup from Settings and export it to another device. This version upgrades the local database, and v0.2.0 cannot open it afterwards. Existing records are kept, and backups made by v0.2.0 can still be restored.

After updating, the administrator should:

- choose the clinic's specialty in Settings, because existing clinics start as general practice;
- add the price list on the Billing page;
- know that reception can create invoices and take payments but cannot see visits or prescriptions, and that doctors cannot see billing.

## Going back to v0.2.0

Anything entered after the update is lost, so correct the problem in a new version when possible.

1. Close Clinic Desk.
2. In `%APPDATA%\com.eyadabox.clinicdesk`, move `clinic-desk.db`, and `clinic-desk.db-wal` and `clinic-desk.db-shm` if present, to another folder. Do not delete them.
3. Copy `backups\clinic-desk-before-upgrade-<number>.db` to that folder's main level and name it `clinic-desk.db`.
4. Install v0.2.0 and open it.

Do not install v0.2.0 first: it shows "Create new workspace" for the upgraded database. That choice keeps a backup but starts an empty clinic.
