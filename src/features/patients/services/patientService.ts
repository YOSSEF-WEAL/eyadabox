import type {
  PatientRepository,
  PatientSearchMode,
} from "../data/patientRepository";
import type {
  CreatePatientInput,
  Patient,
  UpdatePatientInput,
} from "../domain/types";
import { validatePatientInput } from "../domain/validation.ts";
import { normalizePhone } from "../domain/phone.ts";

export const DUPLICATE_PHONE_CODE = "PATIENT_PHONE_DUPLICATE";

export interface PatientSaveOptions {
  /**
   * Explicit user acknowledgement that another active patient already uses the
   * same normalised phone. Without it the service rejects the save; records are
   * never merged automatically.
   */
  acknowledgeDuplicatePhone?: boolean;
}

export class PatientService {
  private readonly repository: PatientRepository;

  constructor(repository: PatientRepository) {
    this.repository = repository;
  }

  async create(
    input: CreatePatientInput,
    options: PatientSaveOptions = {},
  ): Promise<Patient> {
    const validated = validatePatientInput(input);
    await this.assertPhoneIsNotDuplicate(validated.phone, undefined, options);
    return this.repository.create(validated);
  }

  findById(id: string): Promise<Patient | null> {
    return this.repository.findById(id);
  }
  search(query: string, mode: PatientSearchMode = "name"): Promise<Patient[]> {
    return this.repository.search(query, mode);
  }
  recent(limit = 10): Promise<Patient[]> {
    return this.repository.recent(limit);
  }

  /** Active patients whose normalised phone equals the supplied phone. */
  findDuplicatesByPhone(
    phone: string | null | undefined,
    excludeId?: string,
  ): Promise<Patient[]> {
    const normalized = normalizePhone(phone);
    if (!normalized) return Promise.resolve([]);
    return this.repository.findByNormalizedPhone(normalized, excludeId);
  }

  async update(
    id: string,
    input: UpdatePatientInput,
    options: PatientSaveOptions = {},
  ): Promise<Patient> {
    const validated = validatePatientInput(input);
    await this.assertPhoneIsNotDuplicate(validated.phone, id, options);
    return this.repository.update(id, validated);
  }

  archive(id: string): Promise<void> {
    return this.repository.archive(id);
  }

  private async assertPhoneIsNotDuplicate(
    phone: string | null | undefined,
    excludeId: string | undefined,
    options: PatientSaveOptions,
  ): Promise<void> {
    if (!phone || options.acknowledgeDuplicatePhone) return;
    const normalized = normalizePhone(phone);
    if (!normalized) return;
    const duplicates = await this.repository.findByNormalizedPhone(
      normalized,
      excludeId,
    );
    if (duplicates.length > 0) throw new Error(DUPLICATE_PHONE_CODE);
  }
}
