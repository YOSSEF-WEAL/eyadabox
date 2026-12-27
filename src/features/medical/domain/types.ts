export type AllergyState = "not_recorded" | "none_known" | "recorded";
export interface MedicalProfileInput {
  allergyState: AllergyState;
  allergies: string[];
  chronicConditions: string;
  currentMedications: string;
}
export interface MedicalProfile extends MedicalProfileInput {
  revision: number;
}
export const measurementFields = [
  "systolic",
  "diastolic",
  "weightKg",
  "heightCm",
  "temperatureC",
  "pulse",
  "glucoseMgDl",
] as const;
export type MeasurementField = (typeof measurementFields)[number];
export type MeasurementInput = { measuredAt: string; extra?: Record<string, number> } & Record<
  MeasurementField,
  number | null
>;
export interface Measurement extends MeasurementInput {
  id: string;
  authorStaffUserId: string | null;
  authorName: string | null;
  revision: number;
}
export interface MedicalRecord {
  profile: MedicalProfile;
  measurements: Measurement[];
  offeredFields: string[];
}
