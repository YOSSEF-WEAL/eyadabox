import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { clinicalService, type ClinicalPage, type ClinicalRecord } from "@/features/clinical";
import { toothRows, toothFocusIndex } from "@/features/clinical/dental";
import { catalogue } from "@/features/specialties/catalogue";
import Button from "@/components/ui/button/Button";
import ClinicalRecordCard from "./ClinicalRecordCard";
interface Props { patientId: string; page: ClinicalPage; onAdd: (tooth: string) => void; onEdit: (record: ClinicalRecord) => void; onDelete: (record: ClinicalRecord) => void }
export default function ToothChart({ patientId, page, onAdd, onEdit, onDelete }: Props) {
  const { t } = useTranslation();
  const [tooth, setTooth] = useState("11"), [offset, setOffset] = useState(0);
  const [result, setResult] = useState<{ key: string; page: ClinicalPage | null; failed: boolean } | null>(null);
  const guard = useRef(new LatestRequest()), key = `${patientId}:${tooth}:${offset}`;
  useEffect(() => {
    const requests = guard.current;
    void requests.run(() => clinicalService.list(patientId, "all", offset, { formId: "tooth_record", tooth }), (data) => setResult({ key, page: data, failed: false }), () => setResult({ key, page: null, failed: true }), () => {});
    return () => requests.cancel();
  }, [patientId, tooth, offset, key, page]);
  function keyboard(event: KeyboardEvent<HTMLDivElement>) {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>("button[data-tooth]"));
    const current = buttons.indexOf(event.target as HTMLButtonElement); if (current < 0) return;
    event.preventDefault(); buttons[toothFocusIndex(event.key, current, buttons.length)]?.focus();
  }
  const template = catalogue.forms.find((f) => f.id === "tooth_record")!;
  function option(key: string, value: unknown) { const choice = template.fields.find((f) => f.key === key)?.choices?.find((c) => c.value === value); return choice ? t(choice.label) : ""; }
  const history = result?.key === key ? result.page : null;
  return <section className="space-y-3 rounded-xl border border-gray-200 p-4 dark:border-gray-700">
    <h3 className="font-semibold">{t("clinic.clinical.dental.chart")}</h3><p>{t("clinic.clinical.dental.keyboard")}</p>
    <div dir="ltr" className="overflow-x-auto"><div className="min-w-200 space-y-3">
      <div className="flex justify-between gap-4 font-medium"><span>{t("clinic.clinical.dental.right")}</span><span>{t("clinic.clinical.dental.left")}</span></div>
      {toothRows.map((row, index) => <div key={index} className="space-y-2"><p>{t(`clinic.clinical.dental.arch${index}`)}</p><div className="grid grid-cols-16 gap-1" onKeyDown={keyboard}>{row.map((number, position) => {
        const id = String(number), latest = page.toothLatest.find((r) => r.values.tooth === id);
        return <button key={id} type="button" data-tooth={id} aria-pressed={tooth === id} onClick={() => { setTooth(id); setOffset(0); }} className={`${row.length === 10 && position === 0 ? "col-start-4 " : ""}min-w-0 rounded-lg border px-0.5 py-2 text-center break-words text-theme-xs focus-visible:outline-2 focus-visible:outline-brand-500 ${tooth === id ? "border-brand-500 bg-brand-50 text-brand-700 dark:bg-brand-500/15 dark:text-brand-300" : "border-gray-200 bg-white text-gray-700 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-300"}`}>
          <bdi className="block font-semibold">{id}</bdi><span className="mt-1 block">{latest ? option("status", latest.values.status) : <><span aria-hidden="true">—</span><span className="sr-only">{t("clinic.clinical.dental.noRecord")}</span></>}</span>{latest && <span className="block">{option("condition", latest.values.condition)}</span>}
        </button>;
      })}</div></div>)}
    </div></div>
    <h4 className="font-medium">{t("clinic.clinical.dental.history", { tooth })}</h4>
    <Button type="button" size="sm" onClick={() => onAdd(tooth)}>{t("clinic.clinical.dental.add", { tooth })}</Button>
    {result?.key === key && result.failed ? <p role="alert" className="text-error-600 dark:text-error-400">{t("clinic.clinical.errors.unavailable")}</p> : !history ? <p>{t("clinic.actions.loading")}</p> : <>
      {history.records.map((record) => <ClinicalRecordCard key={record.id} record={record} selection={history.selection} onEdit={() => onEdit(record)} onDelete={() => onDelete(record)} />)}
      {!history.records.length && <p>{t("clinic.clinical.dental.empty")}</p>}
      <div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 25))}>{t("clinic.clinical.previous")}</Button><Button type="button" size="sm" variant="outline" disabled={history.nextOffset === null} onClick={() => setOffset(history.nextOffset!)}>{t("clinic.clinical.next")}</Button></div>
    </>}
  </section>;
}
