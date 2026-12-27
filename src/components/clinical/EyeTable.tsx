import { useTranslation } from "react-i18next";
import { catalogue } from "@/features/specialties/catalogue";
import { meaningful } from "@/features/clinical/values";
import { signedDioptre } from "@/features/clinical/calculations";
import { FieldControl } from "./GenericFields";
interface Props { values: Record<string, unknown>; onChange?: (values: Record<string, unknown>) => void; id: string; disabled?: boolean }
export default function EyeTable({ values, onChange, id, disabled }: Props) {
  const { t, i18n } = useTranslation();
  const fields = catalogue.forms.find((f) => f.id === "eye_examination")!.fields;
  const pairs = fields.filter((f) => f.key.endsWith("Right")).map((right) => ({ right, left: fields.find((f) => f.key === right.key.replace(/Right$/, "Left"))!, key: right.key.replace(/Right$/, "") }));
  const numeric = new Intl.NumberFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", { maximumFractionDigits: 6 });
  return <div className="overflow-x-auto" dir="ltr"><table className="w-full table-fixed text-start text-theme-sm text-gray-700 dark:text-gray-300">
    <thead><tr><th className="p-2 text-start" scope="col">{t("clinic.clinical.eye.measurement")}</th><th className="p-2 text-start" scope="col">{t("clinic.clinical.eye.right")}</th><th className="p-2 text-start" scope="col">{t("clinic.clinical.eye.left")}</th></tr></thead>
    <tbody>{pairs.filter(({ right, left }) => onChange || meaningful(values[right.key]) || meaningful(values[left.key])).map(({ right, left, key }) => <tr key={key}>
      <th scope="row" className="p-2 text-start font-medium">{t(`clinic.clinical.eye.${key}`)}{right.unit ? ` (${t(right.unit)})` : ""}</th>
      {[right, left].map((field) => <td key={field.key} className="whitespace-pre-wrap p-2 align-top">{onChange ? <><label className="sr-only" htmlFor={`${id}-${field.key}`}>{t(field.label)}</label><FieldControl field={field} value={values[field.key]} onChange={(value) => onChange({ ...values, [field.key]: value })} id={`${id}-${field.key}`} disabled={disabled} /></> : <bdi dir="ltr">{typeof values[field.key] === "number" ? ["sphere", "cylinder", "add"].includes(key) ? signedDioptre(values[field.key] as number) : numeric.format(values[field.key] as number) : field.choices?.find((c) => c.value === values[field.key]) ? t(field.choices.find((c) => c.value === values[field.key])!.label) : String(values[field.key] ?? "")}</bdi>}</td>)}
    </tr>)}</tbody>
  </table></div>;
}
