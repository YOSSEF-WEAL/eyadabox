import type { MedicalRepository } from "../data/medicalRepository";
import type {
  MedicalProfileInput,
  MeasurementInput,
  Measurement,
} from "../domain/types";
import {
  validateMedicalProfile,
  validateMeasurement,
} from "../domain/validation.ts";
export class MedicalService {
  private repository: MedicalRepository;
  constructor(repository: MedicalRepository) {
    this.repository = repository;
  }
  load(patientId: string) {
    return this.repository.load(patientId);
  }
  saveProfile(patientId: string, revision: number, input: MedicalProfileInput) {
    return this.repository.saveProfile(
      patientId,
      revision,
      validateMedicalProfile(input),
    );
  }
  saveMeasurement(
    patientId: string,
    input: MeasurementInput,
    existing?: Measurement,
  ) {
    return this.repository.saveMeasurement(
      patientId,
      validateMeasurement(input),
      existing,
    );
  }
  deleteMeasurement(value: Measurement) {
    return this.repository.deleteMeasurement(value);
  }
}
