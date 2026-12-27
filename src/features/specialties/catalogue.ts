import source from "./catalogue.json" with { type: "json" };
import type { Catalogue, SpecialtyInput } from "./types";

// Both sides read this exact JSON; no secondary list of specialty/form IDs.
export const catalogue: Catalogue = source as Catalogue;
export function validSelection(input: SpecialtyInput): boolean {
  const ids = [input.primary, ...input.additional];
  return input.additional.length <= 5 && new Set(ids).size === ids.length &&
    ids.every((id) => catalogue.specialties.some((item) => item.id === id));
}
export function activeForms(input: SpecialtyInput): string[] {
  const selected = catalogue.specialties.filter((item) => [input.primary, ...input.additional].includes(item.id));
  return catalogue.forms.filter((form) => selected.some((item) => item.forms.includes(form.id))).map((form) => form.id);
}
export function offeredMeasurements(input: SpecialtyInput): string[] {
  const selected = catalogue.specialties.filter((item) => [input.primary, ...input.additional].includes(item.id));
  return catalogue.measurements.filter((field) => selected.some((item) => item.measurements.includes(field.key))).map((field) => field.key);
}
