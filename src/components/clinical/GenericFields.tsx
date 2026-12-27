import { useTranslation } from "react-i18next";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import TextArea from "@/components/form/input/TextArea";
import Checkbox from "@/components/form/input/Checkbox";
import Button from "@/components/ui/button/Button";
import type { CatalogueField, SpecialtySelection } from "@/features/specialties/types";
import { fieldOffered, meaningful } from "@/features/clinical/values";

export const selectClass = "w-full rounded-lg border border-gray-300 bg-white p-3 text-theme-sm text-gray-800 disabled:opacity-50 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-200";
interface ControlProps { field: CatalogueField; value: unknown; onChange: (value: unknown) => void; id: string; disabled?: boolean; suggestions?: string[] }
export function FieldControl({ field, value, onChange, id, disabled, suggestions = [] }: ControlProps) {
  const { t } = useTranslation();
  if (field.type === "long") return <TextArea id={id} value={typeof value === "string" ? value : ""} onChange={onChange} disabled={disabled} placeholder="" />;
  if (field.type === "choice") return <select id={id} disabled={disabled} value={typeof value === "string" ? value : ""} onChange={(e) => onChange(e.target.value)} className={selectClass}>
    <option value="">{t("clinic.clinical.notEntered")}</option>{field.choices?.map((c) => <option key={c.value} value={c.value}>{t(c.label)}</option>)}
  </select>;
  if (field.type === "multi") {
    const values = Array.isArray(value) ? value as string[] : [];
    return <div id={id} className="grid gap-2 sm:grid-cols-2">{field.choices?.map((c) => <Checkbox key={c.value} label={t(c.label)} checked={values.includes(c.value)} disabled={disabled} onChange={(yes) => onChange(yes ? [...values, c.value] : values.filter((v) => v !== c.value))} />)}</div>;
  }
  return <>
    <Input id={id} type={field.type === "date" ? "date" : ["number", "int"].includes(field.type) ? "number" : "text"} dir={["number", "int"].includes(field.type) ? "ltr" : undefined} step={field.type === "int" ? 1 : .000001} value={typeof value === "string" || typeof value === "number" ? value : ""} disabled={disabled} onChange={(e) => onChange(e.target.value)} list={suggestions.length ? `${id}-suggestions` : undefined} />
    {suggestions.length > 0 && <datalist id={`${id}-suggestions`}>{suggestions.map((key) => <option key={key} value={t(key)} />)}</datalist>}
  </>;
}
interface Props {
  fields: CatalogueField[]; values: Record<string, unknown>; existing?: Record<string, unknown>;
  onChange: (values: Record<string, unknown>) => void; selection: SpecialtySelection;
  id: string; disabled?: boolean; status?: string; suggestions?: Record<string, string[]>; path?: string;
}
export default function GenericFields({ fields, values, existing = {}, onChange, selection, id, disabled, status, suggestions = {}, path = "" }: Props) {
  const { t } = useTranslation();
  const visible = fields.filter((f) => (fieldOffered(f, selection) && (!f.whenClosed || status === "closed")) || meaningful(existing[f.key]) || meaningful(values[f.key]));
  const chunks = Array.from({ length: Math.ceil(visible.length / 8) }, (_, index) => visible.slice(index * 8, index * 8 + 8));
  const grid = (chunk: CatalogueField[]) => <div className="grid gap-4 sm:grid-cols-2">{chunk.map((field) => {
      const key = field.key, value = values[key], fieldId = `${id}-${key}`;
      const locked = disabled || !fieldOffered(field, selection) || (!!field.whenClosed && status !== "closed");
      if (field.type === "rows") {
        const rows = Array.isArray(value) ? value as Record<string, unknown>[] : [];
        const previous = Array.isArray(existing[key]) ? existing[key] as Record<string, unknown>[] : [];
        return <fieldset key={key} className="space-y-3 sm:col-span-2"><legend className="font-medium">{t(field.label)}{field.required ? " *" : ""}</legend>
          {rows.map((row, index) => <div key={index} className="space-y-3 rounded-lg border border-gray-200 p-3 dark:border-gray-700">
            <p>{t("clinic.clinical.row", { number: index + 1 })}</p>
            <GenericFields fields={field.fields ?? []} values={row} existing={previous[index]} onChange={(updated) => onChange({ ...values, [key]: rows.map((r, i) => i === index ? updated : r) })} selection={selection} id={`${fieldId}-${index}`} disabled={locked} suggestions={suggestions} path={`${path}${key}.`} />
            {!locked && <Button type="button" size="sm" variant="outline" onClick={() => onChange({ ...values, [key]: rows.filter((_, i) => i !== index) })}>{t("clinic.clinical.removeRow")}</Button>}
          </div>)}
          {!locked && rows.length < (field.maxRows ?? 40) && <Button type="button" size="sm" variant="outline" onClick={() => onChange({ ...values, [key]: [...rows, {}] })}>{t("clinic.clinical.addRow")}</Button>}
        </fieldset>;
      }
      return <div key={key} className={field.type === "long" || field.type === "multi" ? "sm:col-span-2" : ""}>
        <Label htmlFor={fieldId}>{t(field.label)}{field.unit ? ` (${t(field.unit)})` : ""}{field.required ? " *" : ""}</Label>
        {locked && !disabled && <p className="mb-1 text-theme-xs text-gray-500 dark:text-gray-400">{t("clinic.clinical.keptField")}</p>}
        <FieldControl field={field} value={value} onChange={(next) => onChange({ ...values, [key]: next })} id={fieldId} disabled={locked} suggestions={suggestions[`${path}${key}`]} />
      </div>;
    })}</div>;
  // Only long forms need collapsible groups.
  if (chunks.length <= 1) return grid(visible);
  return <div className="space-y-4">{chunks.map((chunk, group) => <details key={group} open className="rounded-lg border border-gray-200 p-3 dark:border-gray-700">
    <summary className="mb-4 cursor-pointer font-medium text-gray-800 dark:text-gray-200">{t("clinic.clinical.fieldGroup", { first: group * 8 + 1, last: group * 8 + chunk.length })}</summary>
    {grid(chunk)}
  </details>)}</div>;
}
