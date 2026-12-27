import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { catalogue } from "../../specialties/catalogue.ts";
import { validateMeasurement } from "./validation.ts";
import { measurementFields } from "./types.ts";
import { correctionFields, measurementPayload, measurementValue, waistHipRatio, trendPoints } from "./extended.ts";
const empty = { measuredAt: "2026-01-01T00:00:00.123Z", ...Object.fromEntries(measurementFields.map((key) => [key, null])) };
test("all extended limits come from the immutable catalogue and an extra-only row is valid", () => {
  for (const field of catalogue.measurements.filter((f) => !measurementFields.includes(f.key))) {
    assert.equal(validateMeasurement({ ...empty, extra: { [field.key]: field.max } }).extra[field.key], field.max);
    assert.throws(() => validateMeasurement({ ...empty, extra: { [field.key]: field.max + 1 } }), /MEDICAL_INVALID/);
    assert.throws(() => validateMeasurement({ ...empty, extra: { [field.key]: NaN } }), /MEDICAL_INVALID/);
    if (field.exclusiveMin) assert.throws(() => validateMeasurement({ ...empty, extra: { [field.key]: 0 } }), /MEDICAL_INVALID/);
  }
  for (const extra of [{ unknown: 5 }, { weightKg: 50 }, { waistCm: "100" }]) assert.throws(() => validateMeasurement({ ...empty, extra }), /MEDICAL_INVALID/);
});
test("corrections offer current fields plus every stored field and payload keeps typed hidden values", () => {
  const row = { ...empty, weightKg: 80, extra: { waistCm: 90, hipCm: 100 } };
  assert.deepEqual(correctionFields(["systolic", "diastolic", "pulse"], row), ["systolic", "diastolic", "weightKg", "pulse", "waistCm", "hipCm"]);
  const input = measurementPayload(row.measuredAt, { weightKg: "80", waistCm: "90", hipCm: "100", pulse: "0" });
  assert.equal(measurementValue(input, "waistCm"), 90);assert.equal(input.pulse, 0);
  assert.equal(waistHipRatio(input), .9);
  assert.equal(waistHipRatio({ ...row, extra: { waistCm: 90 } }), null);
  assert.equal("waistHipRatio" in validateMeasurement(input), false);
});
test("trend data is sorted, includes zero, omits empty values and chart is lazy with a table alternative", () => {
  const rows = [{ ...empty, measuredAt: "2026-01-03T00:00:00.123Z", pulse: 70 }, { ...empty, pulse: 0 }, { ...empty }];
  assert.deepEqual(trendPoints(rows, "pulse").map((p) => p.value), [0, 70]);
  const chart = readFileSync(new URL("../../../components/medical/MeasurementTrend.tsx", import.meta.url), "utf8");
  assert.ok(chart.includes('lazy(() => import("react-apexcharts"))'));
  assert.ok(chart.includes("<table"));assert.ok(chart.includes("s.points.length >= 2"));
});
