import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import type { Visit } from "@/features/visits";

interface Props { visit: Visit; printing: boolean; onPrint: (withDiagnosis: boolean) => void; onEdit: () => void; onRepeat: () => void; onDelete: () => void }
export default function VisitCard({ visit, printing, onPrint, onEdit, onRepeat, onDelete }: Props) {
  const { t, i18n } = useTranslation(), id = useId();
  const [withDiagnosis, setWithDiagnosis] = useState(false);
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const time = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }), day = new Intl.DateTimeFormat(locale, { dateStyle: "medium" });
  return <article className="space-y-3 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300">
    <div><h3 className="font-semibold text-gray-800 dark:text-white/90">{time.format(new Date(visit.visitedAt))} — {visit.practitionerName}</h3><p className="text-gray-500 dark:text-gray-400">{t("clinic.visits.author", { name: visit.authorName ?? "—" })}{visit.revision > 1 ? ` · ${t("clinic.visits.edited", { time: time.format(new Date(visit.updatedAt)) })}` : ""}</p></div>
    <dl className="grid gap-3 sm:grid-cols-2">{(["complaint", "diagnosis", "advice", "notes"] as const).filter((field) => visit[field]).map((field) => <div key={field}><dt className="text-gray-500 dark:text-gray-400">{t(`clinic.visits.${field}`)}</dt><dd className="whitespace-pre-line wrap-anywhere text-gray-800 dark:text-white/90">{visit[field]}</dd></div>)}</dl>
    {visit.medicines.length > 0 && <div><h4 className="font-semibold">{t("clinic.visits.prescription")}</h4><ol className="mt-1 list-inside list-decimal space-y-1">{visit.medicines.map((item, index) => <li key={index} className="wrap-anywhere"><bdi className="font-medium text-gray-800 dark:text-white/90">{item.medicine}</bdi>{[item.dose, item.frequency, item.duration, item.instructions].filter(Boolean).map((part, position) => <span key={position}> · <bdi>{part}</bdi></span>)}</li>)}</ol></div>}
    {visit.followUpOn && <p>{t("clinic.visits.followUp")}: {day.format(new Date(`${visit.followUpOn}T12:00:00`))}</p>}
    <div className="flex flex-wrap items-center gap-2">
      <Button type="button" size="sm" variant="outline" disabled={printing} onClick={() => onPrint(withDiagnosis)}>{t("clinic.visits.print")}</Button>
      {visit.diagnosis && <label htmlFor={`${id}-diagnosis`} className="flex items-center gap-2"><input id={`${id}-diagnosis`} type="checkbox" className="size-4" checked={withDiagnosis} onChange={(event) => setWithDiagnosis(event.target.checked)} />{t("clinic.visits.printDiagnosis")}</label>}
      {visit.medicines.length > 0 && <Button type="button" size="sm" variant="outline" onClick={onRepeat}>{t("clinic.visits.repeat")}</Button>}
      {visit.editable && <><Button type="button" size="sm" variant="outline" onClick={onEdit}>{t("clinic.actions.edit")}</Button><Button type="button" size="sm" variant="outline" onClick={onDelete}>{t("clinic.visits.delete")}</Button></>}
    </div>
  </article>;
}
