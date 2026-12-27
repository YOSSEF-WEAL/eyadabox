import { useTranslation } from "react-i18next";
import type { CatalogueField } from "@/features/specialties/types";
import { meaningful } from "@/features/clinical/values";
export default function ClinicalValues({ fields, values }: { fields: CatalogueField[]; values: Record<string, unknown> }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 6 });
  return <dl className="grid gap-3 text-theme-sm sm:grid-cols-2">{Object.entries(values).filter(([, value]) => meaningful(value)).map(([key, value]) => {
    const field = fields.find((f) => f.key === key);
    if (field?.type === "rows" && Array.isArray(value)) return <div key={key} className="space-y-2 sm:col-span-2"><dt className="font-medium">{t(field.label)}</dt><dd className="space-y-3">{value.map((row, index) => <div key={index} className="rounded-lg border border-gray-200 p-3 dark:border-gray-700"><ClinicalValues fields={field.fields ?? []} values={row} /></div>)}</dd></div>;
    const option = (v: string) => { const choice = field?.choices?.find((c) => c.value === v); return choice ? t(choice.label) : v; };
    let text = typeof value === "number" ? number.format(value) : Array.isArray(value) ? value.map((v) => option(String(v))).join(t("clinic.specialties.ui.separator")) : option(String(value));
    if (field?.type === "date" && typeof value === "string") text = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(`${value}T12:00:00Z`));
    return <div key={key} className={field?.type === "long" ? "sm:col-span-2" : ""}><dt className="text-gray-500 dark:text-gray-400">{field ? t(field.label) : key}{field?.unit ? ` (${t(field.unit)})` : ""}</dt><dd className="whitespace-pre-wrap break-words text-gray-800 dark:text-gray-200"><bdi>{text}</bdi></dd></div>;
  })}</dl>;
}
