import { invokeData } from "@/lib/database/nativeClient";
import type { CreatePatientInput, Patient, UpdatePatientInput } from "../domain/types";
import type { PatientRepository, PatientSearchMode } from "./patientRepository";

export class SqlitePatientRepository implements PatientRepository {
  create(input: CreatePatientInput): Promise<Patient> {
    return invokeData("patients_save", { patientId: null, input });
  }
  findById(id: string): Promise<Patient | null> {
    return invokeData("patients_find", { patientId: id });
  }
  search(query: string, mode: PatientSearchMode = "name"): Promise<Patient[]> {
    return invokeData("patients_search", { query, mode });
  }
  findByNormalizedPhone(normalized: string, excludeId?: string): Promise<Patient[]> {
    return invokeData("patients_duplicates", { normalized, excludeId: excludeId ?? null });
  }
  recent(limit: number): Promise<Patient[]> {
    return invokeData("patients_recent", { limit });
  }
  update(id: string, input: UpdatePatientInput): Promise<Patient> {
    return invokeData("patients_save", { patientId: id, input });
  }
  archive(id: string): Promise<void> {
    return invokeData("patients_archive", { patientId: id });
  }
}
