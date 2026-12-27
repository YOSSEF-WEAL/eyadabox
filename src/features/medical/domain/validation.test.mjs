import { localMeasurementTime, measurementInstant } from "./dates.ts";
import test from "node:test";
import assert from "node:assert/strict";
import {
  validateMedicalProfile,
  validateMeasurement,
  bmi,
} from "./validation.ts";
const empty = {
  measuredAt: "2026-07-10T10:00:00.000Z",
  systolic: null,
  diastolic: null,
  weightKg: null,
  heightCm: null,
  temperatureC: null,
  pulse: null,
  glucoseMgDl: null,
};
test("not-recorded, none-known and recorded allergies remain distinct and cannot silently become one another", () => {
  for (const state of ["not_recorded", "none_known"])
    assert.equal(
      validateMedicalProfile({
        allergyState: state,
        allergies: [],
        chronicConditions: "",
        currentMedications: "",
      }).allergyState,
      state,
    );
  assert.deepEqual(
    validateMedicalProfile({
      allergyState: "recorded",
      allergies: [" Penicillin "],
      chronicConditions: "",
      currentMedications: "",
      revision: 5,
    }),
    {
      allergyState: "recorded",
      allergies: ["Penicillin"],
      chronicConditions: "",
      currentMedications: "",
    },
  );
  for (const [allergyState, allergies] of [
    ["recorded", []],
    ["none_known", ["Penicillin"]],
    ["not_recorded", ["Penicillin"]],
  ])
    assert.throws(
      () =>
        validateMedicalProfile({
          allergyState,
          allergies,
          chronicConditions: "",
          currentMedications: "",
        }),
      /MEDICAL_INVALID/,
    );
});
test("measurement validation requires one value, both pressure values and rejects nonfinite or impossible inputs", () => {
  assert.throws(() => validateMeasurement(empty), /MEDICAL_INVALID/);
  assert.throws(
    () => validateMeasurement({ ...empty, systolic: 120 }),
    /MEDICAL_INVALID/,
  );
  assert.throws(
    () => validateMeasurement({ ...empty, diastolic: 80 }),
    /MEDICAL_INVALID/,
  );
  assert.throws(
    () => validateMeasurement({ ...empty, systolic: 80, diastolic: 120 }),
    /MEDICAL_INVALID/,
  );
  for (const weightKg of [NaN, Infinity, -1, 0, 2001])
    assert.throws(
      () => validateMeasurement({ ...empty, weightKg }),
      /MEDICAL_INVALID/,
    );
  assert.equal(validateMeasurement({ ...empty, pulse: 0 }).pulse, 0);
  assert.equal(
    validateMeasurement({ ...empty, glucoseMgDl: 4321.125 }).glucoseMgDl,
    4321.125,
  );
  const value = validateMeasurement({
    ...empty,
    systolic: 120,
    diastolic: 80,
    authorStaffUserId: "forged",
    revision: 8,
  });
  assert.equal("authorStaffUserId" in value, false);
  assert.equal("revision" in value, false);
});
test("BMI is derived only from positive same-entry weight and height and is never persisted", () => {
  assert.equal(bmi({ ...empty, weightKg: 72 }), null);
  assert.equal(bmi({ ...empty, heightCm: 180 }), null);
  assert.ok(
    Math.abs(bmi({ ...empty, weightKg: 72, heightCm: 180 }) - 22.222222) <
      0.00001,
  );
  assert.equal(
    "bmi" in validateMeasurement({ ...empty, weightKg: 72, heightCm: 180 }),
    false,
  );
});

test("correcting values preserves the original measured instant and milliseconds through the repeated DST hour", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    const original = "2024-11-03T06:30:15.123Z";
    const local = localMeasurementTime(original);
    assert.equal(local, "2024-11-03T01:30:15.123");
    assert.equal(measurementInstant(local, original), original);
    assert.equal(measurementInstant(local.slice(0, 16), original), original);
    assert.equal(
      measurementInstant("2024-11-03T02:00:00.000", original),
      "2024-11-03T07:00:00.000Z",
    );
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
