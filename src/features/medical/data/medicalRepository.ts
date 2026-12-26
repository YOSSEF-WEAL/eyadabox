import type {
  MedicalRecord,
  MedicalProfileInput,
  MeasurementInput,
  Measurement,
} from "../domain/types";
export interface MedicalRepository {
  load(patientId: string): Promise<MedicalRecord>;
  saveProfile(
    patientId: string,
    expectedRevision: number,
    input: MedicalProfileInput,
  ): Promise<void>;
  saveMeasurement(
    patientId: string,
    input: MeasurementInput,
    existing?: Measurement,
  ): Promise<void>;
  deleteMeasurement(record: Measurement): Promise<void>;
}
