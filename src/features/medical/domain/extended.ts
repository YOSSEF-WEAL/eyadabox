import { catalogue } from "../../specialties/catalogue.ts";
import { measurementFields, type Measurement, type MeasurementInput } from "./types.ts";

export function measurementValue(input: MeasurementInput, key: string): number | null {
  return measurementFields.includes(key as typeof measurementFields[number])
    ? input[key as typeof measurementFields[number]] ?? null : input.extra?.[key] ?? null;
}
export function correctionFields(offered: string[], existing?: MeasurementInput): string[] {
  return catalogue.measurements.filter((field) => offered.includes(field.key) ||
    (existing && measurementValue(existing, field.key) !== null)).map((field) => field.key);
}
export function measurementPayload(measuredAt: string, values: Record<string, string>): MeasurementInput {
  const base = Object.fromEntries(measurementFields.map((key) => [key, values[key]?.trim() ? Number(values[key]) : null]));
  const extra = Object.fromEntries(Object.entries(values).filter(([key, value]) => !measurementFields.includes(key as typeof measurementFields[number]) && value.trim()).map(([key, value]) => [key, Number(value)]));
  return { measuredAt, ...base, extra } as MeasurementInput;
}
export function waistHipRatio(input: MeasurementInput): number | null {
  const waist = input.extra?.waistCm, hip = input.extra?.hipCm;
  return waist !== undefined && hip !== undefined && waist > 0 && hip > 0 ? waist / hip : null;
}
export interface TrendPoint { at: string; value: number }
export function trendPoints(rows: Measurement[], key: string): TrendPoint[] {
  return rows.flatMap((row) => {
    const value = measurementValue(row, key);
    return value === null || !Number.isFinite(value) ? [] : [{ at: row.measuredAt, value }];
  }).sort((a, b) => a.at.localeCompare(b.at));
}
