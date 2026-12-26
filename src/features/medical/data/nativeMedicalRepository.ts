import { invokeData } from "@/lib/database/nativeClient";
import type { MedicalRepository } from "./medicalRepository";
import type {
  MedicalRecord,
  MedicalProfileInput,
  MeasurementInput,
  Measurement,
} from "../domain/types";
export class NativeMedicalRepository implements MedicalRepository {
  load(patientId: string): Promise<MedicalRecord> {
    return invokeData("medical_load", { patientId });
  }
  saveProfile(
    patientId: string,
    expectedRevision: number,
    input: MedicalProfileInput,
  ): Promise<void> {
    return invokeData("medical_save_profile", {
      patientId,
      expectedRevision,
      input,
    });
  }
  saveMeasurement(
    patientId: string,
    input: MeasurementInput,
    existing?: Measurement,
  ): Promise<void> {
    return invokeData("medical_save_measurement", {
      patientId,
      input,
      id: existing?.id ?? null,
      expectedRevision: existing?.revision ?? null,
    });
  }
  deleteMeasurement({ id, revision }: Measurement): Promise<void> {
    return invokeData("medical_delete_measurement", {
      id,
      expectedRevision: revision,
    });
  }
}
