# Task 10 - Confidential clinical notes

Status: implemented, covered by automated tests, and exercised in an isolated development build on 2026-12-25. Not yet tested as an installed release.

## Decisions (approved by the project owner)

- Note contents are encrypted, so a copied database file does not reveal them. `ring` and `zeroize` were approved as direct dependencies; both were already in `Cargo.lock`.
- A recovery key is shown once to the administrator and kept off the device.
- Active doctors and administrators can read notes. Only the author or an administrator can edit or delete one. Receptionists have no access.

## Encryption

- A random 256-bit notes key encrypts each note with AES-256-GCM and a fresh nonce. The patient ID and note ID are authenticated, so a note moved to another patient is reported as damaged.
- The notes key is stored only in wrapped form: per user under Argon2id (64 MiB, 3 iterations, random salt) of their password, under the recovery key, and temporarily under a one-time access code. It is never derived from the stored password hash.
- The unwrapped key lives only in Rust memory. It is cleared on manual lock, sign-out, sign-in, workspace reset, user change, or lost access, and refused after five idle minutes. A restart or resumed session starts locked.
- The recovery key and access codes are 128-bit random values returned to the UI once. No key, password hash or note text is written to the audit log.

## Access flow

1. An administrator enables the feature in Settings with their password and stores the recovery key.
2. For each doctor or other administrator, an administrator with access issues a one-time code from the Staff page. It is bound to that account and expires after 24 hours.
3. The staff member enters the code and their own password on a patient's page. Later they unlock with their password only.

Changing your own password keeps access. An administrator reset removes it because the old password is unknown; issue a new code. Deactivation or a change to receptionist also removes it. Wrong passwords count toward the existing five-attempt, 15-minute lockout.

If an administrator password is forgotten, the sign-in page accepts the recovery key to set a new one. This is the only signed-out password reset and works only after the feature is enabled. If every authorized password and the recovery key are lost, the notes cannot be recovered.

## Commands

| Command | Access |
| --- | --- |
| `private_notes_status`, `_touch`, `_unlock`, `_redeem_code` | Doctor or administrator |
| `private_notes_list`, `_save`, `_delete` | Doctor or administrator, unlocked; edits and deletes need the author or an administrator |
| `private_notes_enable`, `_replace_recovery_key` | Administrator, password confirmed |
| `private_notes_issue_code` | Administrator, unlocked |
| `private_notes_lock` | Any caller; only clears the key |
| `recover_admin_access` | Signed out; requires the recovery key |

## Compatibility

Migration `0005_private_notes.sql` is additive and migrations 1-4 are unchanged. Restore accepts schema 4 backups from v0.1.5 and upgrades them at startup. A v0.1.5 database awaiting that upgrade is treated as healthy, so resetting it needs a saved administrator session. v0.1.5 cannot open a database after the upgrade.

## Limits

- Someone who can write to the database file can delete or corrupt notes, or replace a password hash. They cannot read notes without a password, the recovery key or a live access code. Note counts, authors and times are not encrypted.
- Revoking access does not re-encrypt existing notes. Older backups still open with the password or recovery key that was valid when they were made.
- Malware or an administrator controlling the Windows session can capture passwords or displayed notes.
- Existing patient and appointment notes are unchanged and remain visible to every signed-in role.
- CSV exports do not include confidential notes.

## Development smoke test (2026-12-25)

Run with a separate app identifier and empty test data; the real clinic data folder was not used.

- [x] Onboarding, enabling notes, issuing and redeeming codes, wrong-password and wrong-code messages.
- [x] Notes as author, administrator and second doctor; receptionist refused in the UI and by direct commands.
- [x] Note text absent from the database file; unsaved text kept after a lock; notes key expired five minutes after its last use. Mouse movement over the open notes page counts as use.
- [x] Recovery key resets the administrator password and keeps existing notes readable.
- [x] Restore of a simulated v0.1.5 backup (schema 4, CRLF checksums), upgrade to schema 5, and notes used afterwards.
- [x] English, Arabic RTL and dark mode for the notes screens.

Fixed during the test: five clinic messages used `{{name}}`-style placeholders that were shown literally, such as the archive confirmation.

Still to do on disposable data:

- [ ] Install the published v0.1.5, then upgrade it with a real installer build.
- [ ] Native file dialogs for backup export and import, and the Danger Zone actions.
