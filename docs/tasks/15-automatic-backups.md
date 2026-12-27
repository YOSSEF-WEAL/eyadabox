# 15 — Automatic backups

## Problem

Every backup was manual. A clinic that forgot to make one lost everything if the database was damaged or an update went wrong.

## Behaviour

| Item | Rule |
| --- | --- |
| Regular copy | About one minute after the app opens (a new clinic: within about 10 minutes of setup), then whenever the newest automatic copy is more than 4 hours old. Runs in the background, including on the sign-in screen |
| Retention | The newest copy of each local day, for the 7 most recent days that have one |
| Before an upgrade | One copy before a new version changes an existing database; the newest 3 are kept |
| Content | The whole database, including attachments and the encrypted confidential notes |
| Not started | Before first setup, before the database is ready, or while an incomplete recovery is pending |

- A copy is written to a private staging folder, checked like a restore (integrity, foreign keys, schema, checksums) and only then published. Old copies are removed only after a new one is published, so a damaged database cannot push out good copies.
- Only files with the exact automatic or upgrade name pattern are ever removed. Manual, imported and safety copies are never touched.
- Copies dated in the future (the computer clock was wrong) are neither counted nor removed.
- A failed upgrade copy does not stop the upgrade: every migration is already atomic, and blocking would show the recovery screen, which offers a new empty workspace. The failure is shown to the administrator.
- When the last attempt failed, administrators see a warning on the dashboard and in Settings → Backups. The next attempt is about 10 minutes later.
- The backup list shows type, date and size, newest first. Previously it was sorted by file name, which mixed the types.

## Design

- `src-tauri/src/auto_backup.rs`. No schema change and no new dependency: timing comes from the file names, so restoring an old backup cannot change the schedule.
- `auto_backup_status` (admin only) returns the last copy time, whether the last attempt failed, the interval and the number of days.
- `initialize_database` runs in a background worker so an upgrade copy of a large database does not freeze the window.

## Limits

- Copies are on the **same computer**. They do not protect against theft or a failed disk. Export a copy to another device regularly.
- Copies are as unencrypted as the live database, except confidential notes.
- With large attachments, up to 7 daily and 3 upgrade copies are each about the size of the database.

## Acceptance checks

1. A new copy is made only when none exists from the last 4 hours, and only after setup.
2. Retention keeps the newest copy per day for 7 days and never removes other files.
3. A damaged source publishes nothing and removes nothing.
4. An older database gets a restorable copy at its old schema before it is upgraded; a current database does not.
5. Reception and doctors cannot read the status.

## Verification

Rust: 194 passed, 0 failed, 1 ignored benchmark (8 new tests for checks 1–4 and list details). Frontend: 124 passed. Type checking passed; lint 0 errors and the 5 known warnings. Check 5 relies on the same administrator check as the other backup commands and has no test of its own. The dashboard warning and the Backups tab were opened in Arabic in a browser with simulated native commands.

Then tried in the real desktop application (isolated identifier, invented data): the timer made a copy about a minute after opening; restoring it from Settings returned the earlier records and kept a safety copy; a database built from the v0.2.0 migrations was copied at schema 5, then upgraded to 13 with its patient intact; a database with a broken reference was refused, no existing copy was removed, and the dashboard warning appeared.

Not tried: a full disk, a large real database, and the packaged installer.
