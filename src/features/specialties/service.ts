import { validSelection } from "./catalogue.ts";
import type { SpecialtyInput, SpecialtySelection, SpecialtyPreview } from "./types";

export interface SpecialtyRepository {
  get(): Promise<SpecialtySelection>;
  preview(input: SpecialtyInput, expectedRevision: number): Promise<SpecialtyPreview>;
  save(input: SpecialtyInput, expectedRevision: number): Promise<SpecialtySelection>;
}
function validated(input: SpecialtyInput, revision: number): SpecialtyInput {
  if (!validSelection(input) || !Number.isSafeInteger(revision) || revision < 1) throw new Error("SPECIALTY_INVALID");
  return { primary: input.primary, additional: [...input.additional] };
}
export class SpecialtyService {
  private repository: SpecialtyRepository;
  constructor(repository: SpecialtyRepository) { this.repository = repository; }
  get() { return this.repository.get(); }
  preview(input: SpecialtyInput, revision: number) { return this.repository.preview(validated(input, revision), revision); }
  save(input: SpecialtyInput, revision: number) { return this.repository.save(validated(input, revision), revision); }
}
