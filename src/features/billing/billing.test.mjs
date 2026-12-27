import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { formatMoney, moneyText, parseMoney } from "./domain/money.ts";
import { draftTotals, invoiceInput, newInvoiceId } from "./domain/invoice.ts";
import { billingError } from "./domain/errors.ts";
import { PrintingService } from "../printing/services/printingService.ts";

const line = (patch = {}) => ({ key: 1, serviceId: null, description: "كشف", quantity: "1", price: "300", ...patch });
const draft = (patch = {}) => ({ lines: [line()], discount: "", paid: "", method: "cash", appointmentId: "", practitionerId: "", ...patch });
test("typed pounds become exact piastres and unclear amounts are refused", () => {
  for (const [text, minor] of [["150", 15000], ["150.5", 15050], ["0.29", 29], ["١٥٠٫٧٥", 15075], [" 19.99 ", 1999], ["0", 0]]) assert.equal(parseMoney(text), minor, text);
  for (const text of ["", "1,500", "1.999", "-5", "1e3", "abc", ".5", "12345678"]) assert.equal(parseMoney(text), null, text);
  for (const minor of [0, 5, 50, 15000, 15050, 1999]) assert.equal(parseMoney(moneyText(minor)), minor);
  assert.match(formatMoney(15050, "en"), /150\.50/);
  assert.match(formatMoney(15000, "ar"), /١٥٠/);
});
test("draft totals name the wrong part and build the native input", () => {
  assert.deepEqual(draftTotals(draft({ lines: [line({ quantity: "3", price: "3.35" })], discount: "0.05", paid: "10" })), { subtotal: 1005, total: 1000, error: null, discount: 5, paid: 1000 });
  for (const [patch, error] of [[{ lines: [] }, "lines"], [{ lines: [line({ quantity: "0" })] }, "lines"], [{ lines: [line({ quantity: "1.5" })] }, "lines"], [{ lines: [line({ description: " " })] }, "lines"], [{ lines: [line({ price: "1000001" })] }, "lines"], [{ discount: "301" }, "discount"], [{ discount: "x" }, "discount"], [{ paid: "300.01" }, "paid"], [{ discount: "50", paid: "300" }, "paid"]]) assert.equal(draftTotals(draft(patch)).error, error, JSON.stringify(patch));
  assert.deepEqual(invoiceInput("i", "p", draft({ paid: "100" })), { id: "i", patientId: "p", appointmentId: null, practitionerId: null, items: [{ serviceId: null, description: "كشف", quantity: 1, unitPriceMinor: 30000 }], discountMinor: 0, payment: { amountMinor: 10000, method: "cash" } });
  assert.equal(invoiceInput("i", "p", draft()).payment, null);
  assert.throws(() => invoiceInput("i", "p", draft({ paid: "999" })));
  assert.match(newInvoiceId(), /^[0-9a-f]{32}$/);
});
test("the receipt print carries amounts but no staff names or cancellation reason", async () => {
  const service = new PrintingService({ settings: { get: async () => ({ clinicName: "C", phone: "1", address: "A" }) } });
  const job = await service.receipt({ id: "SECRET_ID", number: 7, patientId: "SECRET_ID", patientName: "P", practitionerName: "D", appointmentId: "SECRET_ID", appointmentStartsAt: null, issuedAt: "2026-01-01T00:00:00.000Z", issuedBy: "SECRET_STAFF", status: "void", voidReason: "SECRET_REASON", revision: 2, subtotalMinor: 5, discountMinor: 0, totalMinor: 5, paidMinor: 0, items: [{ description: "x", quantity: 1, unitPriceMinor: 5 }], payments: [{ receiptNumber: 3, kind: "payment", amountMinor: 5, method: "cash", receivedBy: "SECRET_STAFF", paidAt: "2026-01-01T00:00:00.000Z" }] });
  assert.ok(!JSON.stringify(job).includes("SECRET"));
  assert.equal(job.content.receipt.cancelled, true);
  assert.equal(job.content.receipt.payments[0].amountMinor, 5);
});
test("billing text matches between Arabic and English, including placeholders", () => {
  const [ar, en] = ["ar", "en"].map((locale) => JSON.parse(readFileSync(new URL(`../../locales/${locale}/common.json`, import.meta.url), "utf8")).clinic.billing);
  const flat = (node, path = "") => Object.entries(node).flatMap(([key, value]) => typeof value === "string" ? [`${path}${key}:${(value.match(/\{\w+\}/g) ?? []).sort()}`] : flat(value, `${path}${key}.`));
  assert.deepEqual(flat(ar), flat(en));
  for (const code of ["BILLING_STALE", "BILLING_OVERPAID", "BILLING_DISCOUNT", "BILLING_PRICE_CHANGED", "BILLING_SERVICE_EXISTS", "BILLING_REFUND_REQUIRED", "PATIENT_ARCHIVED"]) assert.ok(key(code) in en.errors, code);
  function key(code) { return billingError(new Error(code), (path) => path).split(".").at(-1); }
  assert.equal(billingError(new Error("نص جاهز"), (path) => path), "نص جاهز");
});
