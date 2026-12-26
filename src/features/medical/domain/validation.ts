import {
  measurementFields,
  type MeasurementInput,
  type MedicalProfileInput,
} from "./types.ts";
export function validateMedicalProfile(
  input: MedicalProfileInput,
): MedicalProfileInput {
  if (
    !["not_recorded", "none_known", "recorded"].includes(input.allergyState) ||
    input.allergies.length > 100 ||
    (input.allergyState === "recorded") !== input.allergies.length > 0
  )
    throw new Error("MEDICAL_INVALID");
  const valid = (text: string, max: number) =>
    !text.includes("\0") && Array.from(text.trim()).length <= max;
  if (
    input.allergies.some((a) => !a.trim() || !valid(a, 1000)) ||
    !valid(input.chronicConditions, 20000) ||
    !valid(input.currentMedications, 20000)
  )
    throw new Error("MEDICAL_INVALID");
  return {
    allergyState: input.allergyState,
    allergies: input.allergies.map((a) => a.trim()),
    chronicConditions: input.chronicConditions.trim(),
    currentMedications: input.currentMedications.trim(),
  };
}
export function validateMeasurement(input: MeasurementInput): MeasurementInput {
  const date = new Date(input.measuredAt);
  if (
    !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/.test(input.measuredAt) ||
    !Number.isFinite(date.getTime()) ||
    date.getUTCFullYear() < 1 ||
    date.toISOString() !== input.measuredAt ||
    (input.systolic === null) !== (input.diastolic === null) ||
    measurementFields.every((key) => input[key] === null)
  )
    throw new Error("MEDICAL_INVALID");
  const bounds = {
    systolic: [0, 1000],
    diastolic: [0, 1000],
    weightKg: [0, 2000],
    heightCm: [0, 400],
    temperatureC: [0, 60],
    pulse: [0, 1000],
    glucoseMgDl: [0, 10000],
  };
  for (const key of measurementFields) {
    const value = input[key],
      range = bounds[key];
    if (
      value !== null &&
      (!Number.isFinite(value) ||
        value < range[0] ||
        value > range[1] ||
        ((key === "weightKg" || key === "heightCm") && value === 0))
    )
      throw new Error("MEDICAL_INVALID");
  }
  if (
    input.systolic !== null &&
    input.diastolic !== null &&
    input.systolic < input.diastolic
  )
    throw new Error("MEDICAL_INVALID");
  return {
    measuredAt: input.measuredAt,
    ...Object.fromEntries(measurementFields.map((key) => [key, input[key]])),
  } as MeasurementInput;
}
export function bmi(
  entry: Pick<MeasurementInput, "weightKg" | "heightCm">,
): number | null {
  return entry.weightKg !== null &&
    entry.heightCm !== null &&
    entry.weightKg > 0 &&
    entry.heightCm > 0
    ? entry.weightKg / (entry.heightCm / 100) ** 2
    : null;
}
