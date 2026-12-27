# 17 — Visits and prescriptions

## Problem

The program had specialty forms and measurements, but no short record of what happened in a visit and no prescription to print.

## Behaviour

| Item | Rule |
| --- | --- |
| Visit | Complaint, diagnosis, advice for the patient, internal notes and a follow-up date, for one doctor and optionally one appointment. An appointment has at most one visit |
| Detailed examination | Stays in the specialty records; the visit does not repeat those fields |
| Prescription | Up to 30 medicines in the visit, each with a name and optional dose, frequency, duration and instructions |
| Suggestions | Medicine names, frequencies and durations already written in this clinic. Doses are never suggested or filled in |
| Repeat | Copies the medicines of an earlier visit of the same patient into a new one for review |
| Allergies | The patient's recorded allergies are shown inside the form. The program does not check medicines against allergies, interactions or doses, and says so |
| Print | Clinic, doctor and specialty, patient name and age, date, medicines, advice, follow-up date and a signature line. The diagnosis is printed only when selected. Internal notes, allergies and staff names are never printed |
| Date | The time of saving, and it cannot be chosen, so a prescription keeps its real issue date |

## Permissions

Administrators and doctors read, write and print. Reception has no access. A doctor edits or deletes only their own visits; the administrator can change any.

## Design

- Migration `0015_visits.sql`: `visits` and `prescription_items`. Existing tables are unchanged. The schema is 15.
- The doctor's name is stored with the visit, so deleting a doctor does not remove the prescriber from old prescriptions.
- Saving a visit and its medicines is one transaction with a revision check. Deleting requires confirmation.
- Audit entries hold IDs and the medicine count, not medical text. Like other clinical records, visits are not encrypted.
- Deleting all patients deletes their visits. Deleting appointments or doctors keeps them.

## Limits

- No drug database, interaction check or electronic prescription service.
- The doctor's syndicate or licence number is not stored, so it is not printed.
- Prints on the program's A4 layout; there is no A5 or pre-printed paper setting.
- Editing replaces the earlier text; previous versions are not kept.

## Acceptance checks

1. A visit and its medicines save, edit, repeat and delete together, in order.
2. A second visit for one appointment, a stale edit, another doctor's visit and reception access are refused.
3. The print contains only the listed fields.
4. Backups from schemas 4–15 open and restore unchanged; a schema 15 backup without these tables is refused.

## Verification

- Rust tests cover ordered saving, editing, deletion, stale and duplicate visits, roles and authorship, invalid input, deleted doctors, suggestions, paging, and backups from schemas 4–15.
- Tried in the real desktop window with isolated fake data: a visit from the waiting page, form errors, save and print, printing with the diagnosis, edit, repeat, duplicate appointment, delete, dark English, and reception access. The prescription was checked in print layout.
- Not checked: a physical printer, a prescription longer than one page, and wording review by a doctor.
