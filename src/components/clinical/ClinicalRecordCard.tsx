import { useTranslation } from "react-i18next";
import type { ClinicalRecord } from "@/features/clinical";
import type { SpecialtySelection } from "@/features/specialties/types";
import { catalogue } from "@/features/specialties/catalogue";
import { formLabel, sessionProgress } from "@/features/clinical/values";
import Button from "@/components/ui/button/Button";
import ClinicalValues from "./ClinicalValues";
interface Props { record: ClinicalRecord; selection: SpecialtySelection; readOnly?: boolean; onEdit?: () => void; onDelete?: () => void }
export default function ClinicalRecordCard({ record, selection, readOnly, onEdit, onDelete }: Props) {
  const { t, i18n } = useTranslation();
  const template = catalogue.forms.find((f) => f.id === record.templateId);
  if (!template) return null;
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const progress = sessionProgress(record);
  const date = record.recordedAt ? new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(record.recordedAt)) : new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(`${record.startedOn}T12:00:00Z`));
  return <article className="space-y-3 rounded-xl border border-gray-200 p-4 dark:border-gray-700">
    <h4 className="font-semibold text-gray-800 dark:text-gray-200">{t(formLabel(template, selection))} — {date}</h4>
    <p className="text-theme-xs text-gray-500 dark:text-gray-400">{t("clinic.medical.author", { name: record.authorName ?? t("clinic.medical.formerStaff") })}{record.status ? ` · ${t(`clinic.clinical.${record.status}`)}` : ""}</p>
    <ClinicalValues fields={template.fields} values={record.values} />
    {progress && <p>{t("clinic.clinical.sessionsRecorded", { count: progress.recorded })}{progress.remaining === null ? "" : ` · ${t("clinic.clinical.sessionsRemaining", { count: progress.remaining })}`}</p>}
    {record.editable && !readOnly && <div className="flex flex-wrap gap-3"><Button type="button" variant="outline" size="sm" onClick={onEdit}>{t("clinic.clinical.edit")}</Button><Button type="button" variant="outline" size="sm" onClick={onDelete}>{t("clinic.clinical.delete")}</Button></div>}
    {readOnly && <p className="text-theme-xs text-gray-500 dark:text-gray-400">{t("clinic.clinical.earlierReadOnly")}</p>}
  </article>;
}
