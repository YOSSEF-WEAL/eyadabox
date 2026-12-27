import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useModal } from "@/hooks/useModal";
import { Modal } from "@/components/ui/modal";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import { catalogue } from "@/features/specialties/catalogue";
import { clinicalService, clinicalError, type ClinicalPage, type ClinicalRecord } from "@/features/clinical";
import { formLabel } from "@/features/clinical/values";
import type { Appointment } from "@/features/appointments";
import ClinicalRecordCard from "./ClinicalRecordCard";
import ClinicalEditor from "./ClinicalEditor";
import { selectClass } from "./GenericFields";
import ToothChart from "./ToothChart";
interface Props { patientId: string; birthDate?: string | null; page: ClinicalPage | null; failed: boolean; appointments: Appointment[]; offset: number; setOffset: (offset: number) => void; reload: () => Promise<void>; onSaved: () => void }
export default function ClinicalRecordsPanel({ patientId, birthDate, page, failed, appointments, offset, setOffset, reload, onSaved }: Props) {
  const { t } = useTranslation();
  const editor = useModal(), deletion = useModal();
  const [formId, setFormId] = useState(""), [selected, setSelected] = useState<ClinicalRecord | undefined>(), [busy, setBusy] = useState(false), [error, setError] = useState("");
  const [initialValues, setInitialValues] = useState<Record<string, unknown>>({});
  const template = catalogue.forms.find((f) => f.id === (selected?.templateId ?? formId));
  async function remove() {
    if (!selected) return;
    setBusy(true); setError("");
    try { await clinicalService.delete(selected); deletion.closeModal(); await reload(); onSaved(); }
    catch (failure) { setError(clinicalError(failure, t)); }
    finally { setBusy(false); }
  }
  function card(record: ClinicalRecord) { return <ClinicalRecordCard key={record.id} record={record} selection={page!.selection} relatedCourses={page!.relatedCourses} birthDate={birthDate} onEdit={() => { setSelected(record); editor.openModal(); }} onDelete={() => { setSelected(record); setError(""); deletion.openModal(); }} />; }
  return <section className="my-6 space-y-4 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300">
    <div className="flex flex-wrap items-center justify-between gap-3"><h2 className="text-theme-lg font-semibold text-gray-800 dark:text-gray-200">{t("clinic.clinical.title")}</h2><Button type="button" variant="outline" size="sm" onClick={() => void reload()}>{t("clinic.medical.refresh")}</Button></div>
    <p>{t("clinic.clinical.plaintext")}</p>
    {failed && <p role="alert" className="text-error-600 dark:text-error-400">{t("clinic.clinical.errors.unavailable")}</p>}
    {!page ? <p>{t("clinic.actions.loading")}</p> : <>
      {[page.selection.primary, ...page.selection.additional].includes("psychiatry") && <p>{t("clinic.clinical.psychiatry")} <a href="#patient-confidential-notes" className="text-brand-500 underline dark:text-brand-400">{t("clinic.clinical.confidentialNotes")}</a></p>}
      {page.openCourses.length > 0 && <div className="space-y-3"><h3 className="font-semibold">{t("clinic.clinical.openCourses")}</h3>{page.openCourses.map(card)}</div>}
      {page.activeForms.includes("tooth_record") && <ToothChart patientId={patientId} page={page} onAdd={(tooth) => { setFormId("tooth_record"); setSelected(undefined); setInitialValues({ tooth }); editor.openModal(); }} onEdit={(record) => { setSelected(record); editor.openModal(); }} onDelete={(record) => { setSelected(record); setError(""); deletion.openModal(); }} />}
      <div className="space-y-3"><Label htmlFor="new-clinical-form">{t("clinic.clinical.newRecord")}</Label><select id="new-clinical-form" className={selectClass} value={page.activeForms.includes(formId) ? formId : ""} onChange={(e) => setFormId(e.target.value)}><option value="">{t("clinic.clinical.chooseForm")}</option>{catalogue.forms.filter((f) => page.activeForms.includes(f.id)).map((f) => <option key={f.id} value={f.id}>{t(formLabel(f, page.selection))}</option>)}</select><Button type="button" disabled={!page.activeForms.includes(formId)} onClick={() => { setSelected(undefined); setInitialValues({}); editor.openModal(); }}>{t("clinic.clinical.newRecord")}</Button></div>
      <h3 className="font-semibold">{t("clinic.clinical.history")}</h3>
      <div className="space-y-3">{page.records.filter((r) => !(r.kind === "course" && r.status === "open")).map(card)}</div>
      <div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 25))}>{t("clinic.clinical.previous")}</Button><Button type="button" size="sm" variant="outline" disabled={page.nextOffset === null} onClick={() => setOffset(page.nextOffset!)}>{t("clinic.clinical.next")}</Button></div>
      <Modal isOpen={editor.isOpen} onClose={() => { if (!busy) editor.closeModal(); }} closeLabel={t("common.close")} className="max-w-4xl">
        {template && <ClinicalEditor key={selected ? `${selected.id}:${selected.revision}` : `${template.id}:new:${editor.isOpen}`} patientId={patientId} template={template} selection={page.selection} existing={selected} initialValues={initialValues} courses={page.openCourses} appointments={appointments} onClose={editor.closeModal} onBusy={setBusy} onSaved={() => { editor.closeModal(); void reload(); onSaved(); }} />}
      </Modal>
      <Modal isOpen={deletion.isOpen} onClose={() => { if (!busy) deletion.closeModal(); }} closeLabel={t("common.close")} className="max-w-lg"><div className="space-y-4 p-6"><h3 className="font-semibold">{t("clinic.clinical.deleteConfirm")}</h3>{error && <p role="alert" className="text-error-600 dark:text-error-400">{error}</p>}<div className="flex justify-end gap-3"><Button type="button" variant="outline" disabled={busy} onClick={deletion.closeModal}>{t("clinic.actions.cancel")}</Button><Button type="button" disabled={busy} onClick={() => void remove()}>{t("clinic.clinical.delete")}</Button></div></div></Modal>
    </>}
  </section>;
}
export function EarlierRecords({ page, birthDate, offset, setOffset }: { page: ClinicalPage | null; birthDate?: string | null; offset: number; setOffset: (offset: number) => void }) {
  const { t } = useTranslation();
  if (!page?.records.length && !offset) return null;
  return <section className="my-6 space-y-4 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300"><h2 className="text-theme-lg font-semibold text-gray-800 dark:text-gray-200">{t("clinic.clinical.earlier")}</h2>{page?.records.map((record) => <ClinicalRecordCard key={record.id} record={record} selection={page.selection} relatedCourses={page.relatedCourses} birthDate={birthDate} readOnly />)}<div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 25))}>{t("clinic.clinical.previous")}</Button><Button type="button" size="sm" variant="outline" disabled={page?.nextOffset == null} onClick={() => setOffset(page!.nextOffset!)}>{t("clinic.clinical.next")}</Button></div></section>;
}
