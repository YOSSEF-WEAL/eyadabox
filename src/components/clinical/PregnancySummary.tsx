import { useTranslation } from "react-i18next";
import type { ClinicalRecord } from "@/features/clinical";
import { localCivilDate, pregnancyCalculation } from "@/features/clinical/calculations";
export default function PregnancySummary({ course, onDate }: { course: ClinicalRecord; onDate?: string }) {
  const { t, i18n } = useTranslation();
  const result = pregnancyCalculation(course.values, onDate ?? localCivilDate(new Date().toISOString()), !onDate && course.status === "closed");
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const number = new Intl.NumberFormat(locale);
  const format = (date: string) => new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(`${date}T12:00:00Z`));
  return <div className="space-y-2 rounded-lg border border-gray-200 p-3 text-theme-sm text-gray-700 dark:border-gray-700 dark:text-gray-300">
    <h5 className="font-medium">{t("clinic.clinical.pregnancy.summary")}</h5>
    <p>{t(result.basis === "lmp" ? "clinic.clinical.pregnancy.fromLmp" : "clinic.clinical.pregnancy.entered")}</p>
    {result.edd && <p>{t("clinic.clinical.pregnancy.edd", { date: format(result.edd) })}</p>}
    {result.weeks === null ? <p>{t("clinic.clinical.checkDates")}</p> : <p>{t("clinic.clinical.pregnancy.age", { weeks: number.format(result.weeks), days: number.format(result.days ?? 0), date: format(result.referenceDate) })}</p>}
  </div>;
}
