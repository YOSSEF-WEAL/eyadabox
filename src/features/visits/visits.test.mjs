import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { emptyMedicine, visitInput, visitIssue } from "./draft.ts";
import { visitError } from "./errors.ts";
import { PrintingService } from "../printing/services/printingService.ts";

const medicine = (patch = {}) => ({ ...emptyMedicine(), medicine: "Panadol", ...patch });
const draft = (patch = {}) => ({ appointmentId: null, practitionerId: "d", complaint: "x", diagnosis: "", advice: "", notes: "", followUpOn: null, medicines: [], ...patch });
test("blank medicine rows are dropped and incomplete ones are reported", () => {
  assert.deepEqual(visitInput("p", draft({ appointmentId: "", medicines: [emptyMedicine(), medicine()] })), { ...draft(), patientId: "p", medicines: [medicine()] });
  assert.equal(visitIssue(draft({ medicines: [medicine({ medicine: " ", dose: "5" })] }), "2026-01-01", false), "medicine");
  assert.equal(visitIssue(draft({ complaint: " ", medicines: [emptyMedicine()] }), "2026-01-01", false), "empty");
  assert.equal(visitIssue(draft({ complaint: "", medicines: [medicine()] }), "2026-01-01", false), null);
  assert.equal(visitIssue(draft({ practitionerId: null }), "2026-01-01", false), "doctor");
  assert.equal(visitIssue(draft({ practitionerId: null }), "2026-01-01", true), null);
  assert.equal(visitIssue(draft({ followUpOn: "2025-12-31" }), "2026-01-01", false), "followUp");
  assert.equal(visitIssue(draft({ followUpOn: "2026-01-01" }), "2026-01-01", false), null);
});
test("the printed prescription carries only its listed fields", async () => {
  const secret = "SECRET";
  const service = new PrintingService({
    settings: { get: async () => ({ clinicName: "C", phone: "1", address: "A" }) },
    patients: { findById: async () => ({ id: secret, fullName: "P", phone: secret, dateOfBirth: "2020-01-15", sex: "male", address: secret, notes: secret, archivedAt: null }) },
  });
  const visit = { id: secret, patientId: secret, appointmentId: secret, practitionerId: secret, practitionerName: "D", practitionerSpecialty: "S", complaint: secret, diagnosis: "DIAGNOSIS", advice: "rest", notes: secret, followUpOn: "2026-02-01", authorName: secret, visitedAt: "2026-01-20T12:00:00.000Z", updatedAt: secret, revision: 1, editable: true, medicines: [medicine({ dose: "5 ml" })] };
  const job = await service.prescription(visit, false);
  assert.ok(!JSON.stringify(job).includes(secret) && !JSON.stringify(job).includes("DIAGNOSIS"));
  assert.deepEqual([job.content.prescription.age.years, job.content.prescription.medicines[0].dose], [6, "5 ml"]);
  assert.equal((await service.prescription(visit, true)).content.prescription.diagnosis, "DIAGNOSIS");
});
test("visit text matches between Arabic and English and covers every error", () => {
  const [ar, en] = ["ar", "en"].map((locale) => JSON.parse(readFileSync(new URL(`../../locales/${locale}/common.json`, import.meta.url), "utf8")).clinic.visits);
  const flat = (node, path = "") => Object.entries(node).flatMap(([key, value]) => typeof value === "string" ? [`${path}${key}:${(value.match(/\{\w+\}/g) ?? []).sort()}`] : flat(value, `${path}${key}.`));
  assert.deepEqual(flat(ar), flat(en));
  for (const code of ["VISIT_STALE", "VISIT_EXISTS", "VISIT_EMPTY", "VISIT_DOCTOR_REQUIRED", "VISIT_FOLLOW_UP"]) assert.ok(visitError(new Error(code), (key) => key).split(".").at(-1) in en.errors, code);
});
