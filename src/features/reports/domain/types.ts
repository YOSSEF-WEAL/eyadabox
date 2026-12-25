export interface LocalDay {
  date: string;
  from: string;
  to: string;
}
export interface ReportInput {
  days: LocalDay[];
  practitionerId: string | null;
}
export const statuses = [
  "scheduled",
  "confirmed",
  "arrived",
  "completed",
  "no_show",
  "cancelled",
] as const;
export type Counts = { total: number } & Record<
  (typeof statuses)[number],
  number
>;
export interface ReportPractitioner {
  id: string;
  displayName: string;
  isActive: boolean;
}
export interface ClinicReport {
  from: string;
  to: string;
  practitionerId: string | null;
  counts: Counts;
  perDay: { date: string; counts: Counts }[];
  perPractitioner: (ReportPractitioner & { counts: Counts })[];
  registeredPatients: number;
  practitioners: ReportPractitioner[];
}
export type RangePreset = "today" | "week" | "month" | "custom";
