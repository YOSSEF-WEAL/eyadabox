import type { ClinicalRepository, ClinicalRecord, ClinicalFilter, CourseInput, EntryInput } from "./types";
export class ClinicalService {
  private repository: ClinicalRepository;
  constructor(repository: ClinicalRepository) { this.repository = repository; }
  list(patientId: string, scope: "active" | "earlier" | "all", offset = 0, filter?: ClinicalFilter) { return this.repository.list(patientId, scope, offset, filter ? { formId: filter.formId, tooth: filter.tooth } : undefined); }
  saveCourse(input: CourseInput, existing?: ClinicalRecord) {
    const { patientId, templateId, valuesJson, startedOn, endedOn, status } = input;
    return this.repository.saveCourse({ patientId, templateId, valuesJson, startedOn, endedOn, status }, existing);
  }
  saveEntry(input: EntryInput, existing?: ClinicalRecord) {
    const { patientId, templateId, valuesJson, recordedAt, courseId, appointmentId, measurement } = input;
    return this.repository.saveEntry({ patientId, templateId, valuesJson, recordedAt, courseId, appointmentId, measurement }, existing);
  }
  delete(record: ClinicalRecord) { return this.repository.delete(record); }
}
