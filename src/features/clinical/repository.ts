import { invokeData } from "@/lib/database/nativeClient";
import type { ClinicalRepository, ClinicalRecord, ClinicalPage, ClinicalFilter, CourseInput, EntryInput } from "./types";
export class NativeClinicalRepository implements ClinicalRepository {
  list(patientId: string, scope: "active" | "earlier" | "all", offset: number, filter?: ClinicalFilter): Promise<ClinicalPage> { return invokeData("clinical_records_list", { patientId, scope, offset, limit: 25, formId: filter?.formId ?? null, tooth: filter?.tooth ?? null }); }
  saveCourse(input: CourseInput, existing?: ClinicalRecord): Promise<string> { return invokeData("clinical_course_save", { input, id: existing?.id ?? null, expectedRevision: existing?.revision ?? null }); }
  saveEntry(input: EntryInput, existing?: ClinicalRecord): Promise<string> { return invokeData("clinical_entry_save", { input, id: existing?.id ?? null, expectedRevision: existing?.revision ?? null }); }
  delete(record: ClinicalRecord): Promise<void> { return invokeData(record.kind === "course" ? "clinical_course_delete" : "clinical_entry_delete", { id: record.id, expectedRevision: record.revision, confirmation: "DELETE" }); }
}
