import type {
  CreatePatientInput,
  Patient,
  UpdatePatientInput,
} from "../domain/types";

export type PatientSearchMode = "name" | "phone" | "id";

export interface PatientRepository {
  create(input: CreatePatientInput): Promise<Patient>;
  findById(id: string): Promise<Patient | null>;
  search(query: string, mode?: PatientSearchMode): Promise<Patient[]>;
  /** Active (non-archived) patients whose normalised phone equals `normalized`. Never merges records. */
  findByNormalizedPhone(
    normalized: string,
    excludeId?: string,
  ): Promise<Patient[]>;
  recent(limit: number): Promise<Patient[]>;
  update(id: string, input: UpdatePatientInput): Promise<Patient>;
  archive(id: string): Promise<void>;
}
