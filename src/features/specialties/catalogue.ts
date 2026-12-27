import source from "./catalogue.json" with { type: "json" };
import type { Catalogue, SpecialtyInput } from "./types";

// Both sides read this exact JSON; no secondary list of specialty/form IDs.
export const catalogue: Catalogue = source as Catalogue;
export function validSelection(input: SpecialtyInput): boolean {
  const ids = [input.primary, ...input.additional];
  return input.additional.length <= 5 && new Set(ids).size === ids.length &&
    ids.every((id) => catalogue.specialties.some((item) => item.id === id));
}
/** Order of additional specialties has no meaning, so only a real change can be previewed. */
export function sameSelection(a: SpecialtyInput, b: SpecialtyInput): boolean {
  return a.primary === b.primary && a.additional.length === b.additional.length && a.additional.every((id) => b.additional.includes(id));
}
export function activeForms(input: SpecialtyInput): string[] {
  const selected = catalogue.specialties.filter((item) => [input.primary, ...input.additional].includes(item.id));
  return catalogue.forms.filter((form) => selected.some((item) => item.forms.includes(form.id))).map((form) => form.id);
}
export function offeredMeasurements(input: SpecialtyInput): string[] {
  const selected = catalogue.specialties.filter((item) => [input.primary, ...input.additional].includes(item.id));
  return catalogue.measurements.filter((field) => selected.some((item) => item.measurements.includes(field.key))).map((field) => field.key);
}
