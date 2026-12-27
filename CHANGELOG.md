# Changelog

## Unreleased

### Added

- Visit records with prescriptions for doctors and administrators: complaint, diagnosis, advice, follow-up date, up to 30 medicines, repeat from an earlier visit, and prescription printing. Recorded allergies are shown while writing; the program does not check doses, interactions or allergies. Reception has no access and the data is not encrypted.
- Clinic billing for administrators and reception: price list, invoices with discount and part payments, cancellation with a recorded refund, printable receipts, daily collection by method and doctor, and amounts owed. Doctors have no access. Receipts are internal, not tax invoices.
- Automatic backups every 4 hours while the app is open, keeping one per day for 7 days, plus a copy before each database upgrade. Administrators are warned when a backup fails. Backup lists show type, date and size.
- Clinic specialty selection during first setup and in an administrator Settings tab, with a shared 16-specialty catalogue, change preview, confirmation and stale-edit protection.
- Specialty records for 16 specialties: 35 forms, open courses such as pregnancies and treatment plans, a tooth chart, a right/left eye table, and pregnancy and child-age calculations. Changing specialty keeps earlier records readable. Records are not encrypted.
- Specialty measurements such as waist, body fat and head circumference, with a trend chart.
- Patient attachments stored in SQLite, with native type/size checks, clinician-only image preview/copy/delete, and metadata access for reception. Files are not encrypted.
- Backup settings show current attachment size; large file and backup operations run in background workers.
- Repeated appointments with editable previews, atomic group saving, series badges and protected this/later cancellation.
- Doctor/admin medical profiles with distinct allergy states, medications/conditions and authored measurement history. This data is not encrypted and is excluded from printing and CSV.
- Waiting page with arrival, call-in, return, completion, no-show and manual ordering, including legacy arrivals with unknown arrival times.
- Practitioner time off: administrators can manage whole-day periods after reviewing affected appointments; all staff can see them in practitioner profiles and the calendar.
- A separate confirmation is required to book or move an appointment onto time off. Existing appointments are kept unchanged.

### Changed

- Schema 15 adds visits and prescriptions; supported schema-4 and later backups still restore and upgrade.
- Schema 14 adds billing tables; supported schema-4 and later backups still restore and upgrade. Deleting all patients also deletes their invoices.
- Schemas 12 and 13 add specialty measurements and records; supported schema-4 and later backups still restore and upgrade.
- Schema 11 stores clinic specialty choices and their revision; older supported databases become general practice without changing existing records. First setup now commits the specialty, administrator and session atomically.
- Schema 10 separates attachment metadata from file BLOBs; supported schema-4 and later backups still restore and upgrade.
- Schema 9 adds appointment series links; schema-4 and later supported backups still restore and upgrade.
- Schema 6 adds practitioner time off. Schema-4 and schema-5 backups can still restore and upgrade.
- Schema 7 adds a separate waiting queue without changing appointment statuses; older supported backups still restore and upgrade.
- Schema 8 adds medical profiles and measurements while preserving restore support from schema 4 onward.

## 0.2.0

**Before updating:** create a backup from Settings. This version upgrades the local database, and v0.1.5 cannot open it afterwards. Existing records are kept, and backups made by v0.1.5 can still be restored.

### Added

- Encrypted confidential clinical notes, readable only by staff who were given access, with a recovery key.
- Reports for administrators: appointment totals, completion and no-show rates, by day and by practitioner.
- Printing for reports, the daily schedule and patient summaries. Notes are never printed.

### Changed

- The calendar, dashboard and notifications load only the period they need and show the right patient name in clinics with more than 100 patients.
- The Arabic calendar shows Arabic month, day and view names. Weeks start on Saturday.
- Opening a notification goes to the day of that appointment.
- All clinic data is read and written through checks on the signed-in user's session and role.

### Fixed

- Messages that showed placeholders instead of names and times.
- Calendar events that overlapped the next day and time labels that were cut off.
