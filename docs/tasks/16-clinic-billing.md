# 16 — Clinic billing

## Problem

The clinic could not record a price, a payment, what a patient still owes, or what was collected in a day.

## Behaviour

| Item | Rule |
| --- | --- |
| Price list | Services with a name and price. The administrator adds, edits and deactivates them; nothing is preloaded because prices differ between clinics |
| Invoice | One patient, 1–50 lines, optional visit and doctor, optional discount. A line is a listed service at its current price, or free text with its own price |
| Payment | Cash, card, InstaPay, mobile wallet or other. May be made with the invoice or later, in parts, and never exceeds what remains |
| Correction | Invoices and payments are never edited or deleted. The administrator cancels an invoice with a reason; anything paid is recorded as a refund in the same step, and a correct invoice is issued |
| Receipt | Printable, with lines, discount, payments and what remains |
| Daily collection | Money received, by method and by doctor, refunds, invoices and discounts, with every payment and who took it |
| Amounts owed | Patients with a remaining balance, highest first |

## Permissions

| | Administrator | Reception | Doctor |
| --- | --- | --- | --- |
| Create invoices, take payments, print receipts | Yes | Yes | No |
| Daily collection | Any period up to a year | Today only | No |
| Amounts owed | Yes | Yes | No |
| Price list changes, cancel an invoice | Yes | No | No |

A doctor who runs the clinic uses the administrator account.

## Design

- Migration `0014_billing.sql`: `billing_services`, `invoices`, `invoice_items`, `invoice_payments`. Existing tables are unchanged. The schema is 14.
- Amounts are whole piastres (integers) in Egyptian pounds. No floating-point amount is stored or added.
- Invoice and receipt numbers come from `AUTOINCREMENT`, so a number is not reused after records are deleted.
- The caller supplies the invoice ID. Repeating a request whose answer was lost returns the first invoice instead of charging twice. Payments and cancellation require the current revision for the same reason.
- A listed service must match its current price. A price changed while the form was open is refused, not charged silently.
- Lines keep their own name and price, so later price changes do not alter old invoices.
- Audit entries hold IDs and counts only, not amounts.
- Deleting all patients also deletes their invoices, after the existing safety backup. Deleting all appointments or doctors keeps the invoices.

## Limits

- This is an internal clinic record, not an official tax invoice and not connected to the Egyptian Tax Authority.
- No expenses, doctor shares, insurance companies, deposits without an invoice, or card-terminal connection.

## Acceptance checks

1. Totals and balances are exact with discounts, parts and piastres.
2. A payment above the remaining amount, a stale revision and a repeated request cannot change money twice.
3. Cancelling records the refund, and the day's net matches the money left.
4. A doctor is refused every command; reception is refused prices, cancellation and other days.
5. Backups from schemas 4–14 open and restore unchanged; a schema 14 backup without its billing tables is refused.

## Verification

- Rust tests cover totals, part payments, repeated and stale requests, cancellation, roles, price changes, invalid input, bulk deletion, paging, and backups from schemas 4–14.
- Tried in the real desktop window with isolated fake data, in Arabic and in dark English: price list, invoice from a waiting visit, payments, cancellation with refund, daily collection, amounts owed, and access for all three roles. The receipt was checked in print layout.
- Not checked: a physical printer, receipt-roll paper sizes, and a large number of invoices.
- The “has an invoice” label in the visit list considers only the invoices on the page being viewed.
