import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { civilDate, pregnancyCalculation, ageOn, signedDioptre } from "./calculations.ts";
test("EDD handles leap day, year end and 21/28/35-day cycles without DST arithmetic", () => {
  assert.equal(pregnancyCalculation({ lmpDate: "2024-02-29" }, "2024-03-07").edd, "2024-12-05");
  assert.equal(pregnancyCalculation({ lmpDate: "2023-12-31" }, "2024-01-07").edd, "2024-10-06");
  for (const [cycle, expected] of [[21, "2024-09-30"], [28, "2024-10-07"], [35, "2024-10-14"]]) assert.equal(pregnancyCalculation({ lmpDate: "2024-01-01", cycleDays: cycle }, "2024-05-01").edd, expected);
  assert.deepEqual([pregnancyCalculation({ lmpDate: "2024-02-29" }, "2024-03-07").weeks, pregnancyCalculation({ lmpDate: "2024-02-29" }, "2024-03-07").days], [1, 0]);
  assert.equal(civilDate("0099-02-28").getUTCFullYear(), 99);
});
test("override and closed outcome dating are explicit and impossible or out-of-window dates show no gestational number", () => {
  const values = { eddOverride: "2024-10-07", outcomeDate: "2024-09-30" };
  assert.equal(pregnancyCalculation(values, "2026-01-01", true).weeks, 39);
  assert.equal(pregnancyCalculation(values, "2026-01-01", true).basis, "entered");
  assert.equal(pregnancyCalculation({ lmpDate: "2024-01-01" }, "2023-12-31").weeks, null);
  assert.equal(pregnancyCalculation({ lmpDate: "2024-01-01" }, "2024-11-12").weeks, null);
  for (const values of [{ lmpDate: "2025-02-29" }, { eddOverride: "2024-13-01" }, { lmpDate: "2024-01-01", cycleDays: 19 }, {}]) assert.equal(pregnancyCalculation(values, "2024-05-01").edd, null);
  assert.equal(pregnancyCalculation({ lmpDate: "2024-01-01" }, "2024-05-01", true).weeks, null);
});
test("child age uses the record date, missing birth dates stay absent, and calendar month ends are clamped", () => {
  assert.deepEqual(ageOn("2024-02-29", "2025-02-28"), { years: 1, months: 0, days: 0 });
  assert.deepEqual(ageOn("2024-01-31", "2024-03-01"), { years: 0, months: 1, days: 1 });
  assert.deepEqual(ageOn("2023-12-25", "2024-01-01"), { years: 0, months: 0, days: 7 });
  assert.equal(ageOn(null, "2024-01-01"), null);assert.equal(ageOn("2025-01-01", "2024-01-01"), null);
});
test("eye signed values keep signs and table uses fixed labelled right/left columns in both locales", () => {
  assert.equal(signedDioptre(-.5), "-0.50");assert.equal(signedDioptre(1.25), "+1.25");assert.equal(signedDioptre(0), "+0.00");
  const table = readFileSync(new URL("../../components/clinical/EyeTable.tsx", import.meta.url), "utf8");
  assert.ok(table.includes('dir="ltr"'));assert.ok(table.indexOf('t("clinic.clinical.eye.right")') < table.indexOf('t("clinic.clinical.eye.left")'));
});
