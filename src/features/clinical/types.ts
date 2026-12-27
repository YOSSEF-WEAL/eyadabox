import type { SpecialtySelection } from "../specialties/types";
import type { MeasurementInput } from "../medical/domain/types";
export interface ClinicalRecord {
  id: string; patientId: string; templateId: string; templateVersion: number;
  values: Record<string, unknown>; authorStaffUserId: string | null; authorName: string | null;
  revision: number; createdAt: string; updatedAt: string; kind: "course" | "entry";
  status: "open" | "closed" | null; startedOn: string | null; endedOn: string | null;
  recordedAt: string | null; courseId: string | null; appointmentId: string | null;
  editable: boolean; entryCounts: Record<string, number>;
}
export interface EyePoint { at: string; right: number | null; left: number | null }
export interface ClinicalPage { records: ClinicalRecord[]; openCourses: ClinicalRecord[]; nextOffset: number | null; activeForms: string[]; selection: SpecialtySelection; relatedCourses: ClinicalRecord[]; eyeTrend: EyePoint[]; toothLatest: ClinicalRecord[] }
export interface ClinicalFilter { formId: string; tooth?: string }
export interface CourseInput { patientId: string; templateId: string; valuesJson: string; startedOn: string; endedOn: string | null; status: "open" | "closed" }
export interface EntryInput { patientId: string; templateId: string; valuesJson: string; recordedAt: string; courseId: string | null; appointmentId: string | null; measurement: MeasurementInput | null }
export interface ClinicalRepository {
  list(patientId: string, scope: "active" | "earlier" | "all", offset: number, filter?: ClinicalFilter): Promise<ClinicalPage>;
  saveCourse(input: CourseInput, existing?: ClinicalRecord): Promise<string>;
  saveEntry(input: EntryInput, existing?: ClinicalRecord): Promise<string>;
  delete(record: ClinicalRecord): Promise<void>;
}
