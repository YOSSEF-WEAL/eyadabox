import type { CatalogueField, CatalogueForm, SpecialtySelection } from "../specialties/types";
import { fieldOffered, meaningful } from "./values.ts";

/** Names what the native validation would refuse, with the same limits; native stays the authority. */
export interface FieldIssue { labels: string[]; row?: number; kind: "required" | "range" | "above" | "whole" | "long" | "lmpOrEdd" | "axis" | "empty"; min?: number; max?: number }

function fieldIssue(field: CatalogueField, value: unknown): FieldIssue | null {
  const labels = [field.label];
  if (!meaningful(value)) return field.required ? { labels, kind: "required" } : null;
  if (field.type === "text" || field.type === "long") return [...String(value)].length > (field.maxLength ?? 0) ? { labels, kind: "long", max: field.maxLength } : null;
  if (field.type !== "number" && field.type !== "int") return null;
  const number = Number(value), { min, max } = field;
  if (field.exclusiveMin && number <= (min ?? -Infinity)) return { labels, kind: "above", min, max };
  if (!Number.isFinite(number) || number < (min ?? -Infinity) || number > (max ?? Infinity)) return { labels, kind: "range", min, max };
  return field.type === "int" && !Number.isInteger(number) ? { labels, kind: "whole" } : null;
}
function issuesIn(fields: CatalogueField[], values: Record<string, unknown>): FieldIssue[] {
  return fields.flatMap((field) => {
    const value = values[field.key];
    if (field.type === "rows" && Array.isArray(value) && meaningful(value)) return value.flatMap((row, index) => issuesIn(field.fields ?? [], row as Record<string, unknown>).map((issue) => ({ ...issue, labels: [field.label, ...issue.labels], row: index + 1 })));
    const issue = fieldIssue(field, value);
    return issue ? [issue] : [];
  });
}
export function formIssues(form: CatalogueForm, values: Record<string, unknown>, selection: SpecialtySelection, status?: string, allowEmpty = false): FieldIssue[] {
  const editable = form.fields.filter((field) => fieldOffered(field, selection) && (!field.whenClosed || status === "closed"));
  const issues = issuesIn(editable, values);
  const label = (key: string) => form.fields.find((field) => field.key === key)!.label;
  for (const rule of form.rules ?? []) {
    if (rule === "lmp_or_edd" && !meaningful(values.lmpDate) && !meaningful(values.eddOverride)) issues.push({ labels: [label("lmpDate"), label("eddOverride")], kind: "lmpOrEdd" });
    if (rule.startsWith("cylinder_axis_")) {
      const side = rule.endsWith("right") ? "Right" : "Left";
      if ((Number(values[`cylinder${side}`] || 0) !== 0) !== meaningful(values[`axis${side}`])) issues.push({ labels: [label(`axis${side}`)], kind: "axis" });
    }
  }
  if (!issues.length && !allowEmpty && !Object.entries(values).some(([key, value]) => key !== "notes" && meaningful(value))) issues.push({ labels: [], kind: "empty" });
  return issues;
}
export function issueText(issue: FieldIssue, t: (key: string, values?: Record<string, unknown>) => string): string {
  const name = issue.labels.map((label) => t(label)).join(" — ");
  return t(`clinic.clinical.issues.${issue.kind}`, { field: issue.row ? `${name} (${t("clinic.clinical.row", { number: issue.row })})` : name, min: issue.min, max: issue.max });
}
/** A required list opens with one row, so its inputs are visible. */
export function startingRows(fields: CatalogueField[]): Record<string, unknown> {
  return Object.fromEntries(fields.filter((field) => field.type === "rows" && field.required && !field.retired).map((field) => [field.key, [{}]]));
}
