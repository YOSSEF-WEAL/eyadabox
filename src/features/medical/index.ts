import { NativeMedicalRepository } from "./data/nativeMedicalRepository";
import { MedicalService } from "./services/medicalService";
export const medicalService = new MedicalService(new NativeMedicalRepository());
export type {
  MedicalRecord,
  MedicalProfile,
  MedicalProfileInput,
  Measurement,
  MeasurementInput,
} from "./domain/types";
