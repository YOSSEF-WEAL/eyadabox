import type { CatalogueField, CatalogueForm, SpecialtySelection } from "../specialties/types";
import type { ClinicalRecord } from "./types";
export function sessionProgress(record: ClinicalRecord): { recorded: number; remaining: number | null } | null {
  const session = ({ therapy_course: "therapy_session", laser_course: "laser_session", dental_plan: "dental_session" } as Record<string, string>)[record.templateId];
  if (!session) return null;
  const recorded = record.entryCounts[session] ?? 0, planned = record.values.plannedSessions;
  return { recorded, remaining: typeof planned === "number" ? Math.max(0, planned - recorded) : null };
}
export function meaningful(value: unknown): boolean {
  if (value === null || value === undefined || value === "") return false;
  if (typeof value === "string") return !!value.trim();
  if (Array.isArray(value)) return value.some(meaningful);
  if (typeof value === "object") return Object.values(value).some(meaningful);
  return true;
}
export function fieldOffered(field: CatalogueField, selection: SpecialtySelection): boolean {
  return !field.retired && (!field.specialties || field.specialties.some((id) => [selection.primary, ...selection.additional].includes(id)));
}
// A clinic with several specialties gets every specialty's suggestions once.
export function formSuggestions(form: CatalogueForm, selection: SpecialtySelection): Record<string, string[]> {
  const merged: Record<string, string[]> = {};
  for (const id of [selection.primary, ...selection.additional]) for (const [field, keys] of Object.entries(form.suggestions?.[id] ?? {})) merged[field] = [...new Set([...(merged[field] ?? []), ...keys])];
  return merged;
}
// Stored JSON has no reading order; history follows the form, unknown keys last.
export function orderedValues(fields: CatalogueField[], values: Record<string, unknown>): Array<[string, unknown]> {
  const position = (key: string) => { const index = fields.findIndex((f) => f.key === key); return index < 0 ? fields.length : index; };
  return Object.entries(values).filter(([, value]) => meaningful(value)).sort(([a], [b]) => position(a) - position(b));
}
export function formLabel(form: CatalogueForm, selection: SpecialtySelection): string {
  return form.specialtyLabels?.[selection.primary] ?? form.label;
}
export function draftValues(fields: CatalogueField[], values: Record<string, unknown>): Record<string, unknown> {
  return Object.fromEntries(Object.entries(values).map(([key, value]) => {
    const field = fields.find((f) => f.key === key);
    return [key, field?.type === "rows" && Array.isArray(value) ? value.map((row) => draftValues(field.fields ?? [], row)) : typeof value === "number" ? String(value) : value];
  }));
}
export function encodedValues(fields: CatalogueField[], values: Record<string, unknown>, existing: Record<string, unknown> = {}): Record<string, unknown> {
  return Object.fromEntries(Object.entries(values).flatMap(([key, value]) => {
    const field = fields.find((f) => f.key === key);
    if (!field) return [[key, value]]; // Native rejects unknown keys, never silently discards them.
    if (field.retired) return key in existing ? [[key, existing[key]]] : [];
    if (!meaningful(value)) return [];
    if (field.type === "number" || field.type === "int") {
      const number = Number(value);
      if (!Number.isFinite(number)) throw new Error("CLINICAL_INVALID");
      return [[key, number]];
    }
    if (field.type === "rows" && Array.isArray(value)) return [[key, value.map((row) => encodedValues(field.fields ?? [], row))]];
    return [[key, value]];
  }));
}
