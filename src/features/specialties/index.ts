import { SpecialtyService } from "./service";
import { NativeSpecialtyRepository } from "./repository";
export const specialtyService = new SpecialtyService(new NativeSpecialtyRepository());
export { catalogue, validSelection, sameSelection, activeForms, offeredMeasurements } from "./catalogue";
export { specialtyError } from "./errors";
export type { SpecialtyInput, SpecialtySelection, SpecialtyPreview } from "./types";
