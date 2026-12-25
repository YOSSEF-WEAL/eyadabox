# Changelog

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
