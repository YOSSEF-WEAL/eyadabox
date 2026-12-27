import { NativeClinicalRepository } from "./repository";
import { ClinicalService } from "./service";
export const clinicalService = new ClinicalService(new NativeClinicalRepository());
export { clinicalError } from "./errors";
export type { ClinicalRecord, ClinicalPage, CourseInput, EntryInput } from "./types";
