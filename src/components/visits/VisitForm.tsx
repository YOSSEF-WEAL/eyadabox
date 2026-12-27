import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import TextArea from "@/components/form/input/TextArea";
import AllergyBanner from "@/components/medical/AllergyBanner";
import { SelectField, ErrorText } from "@/components/billing/fields";
import type { Appointment } from "@/features/appointments";
import type { MedicalProfile } from "@/features/medical";
import type { Practitioner } from "@/features/practitioners";
import { localCivilDate } from "@/features/clinical/calculations";
import { visitError, visitService, type Medicine, type Visit, type VisitSuggestions } from "@/features/visits";
import { emptyMedicine, visitInput, visitIssue, type VisitDraft } from "@/features/visits/draft";

export interface AllergyState { profile?: MedicalProfile; loading: boolean; failed: boolean }
interface Props { patientId: string; existing?: Visit; initial: VisitDraft; appointments: Appointment[]; practitioners: Practitioner[]; allergies: AllergyState; onBusy: (busy: boolean) => void; onClose: () => void; onSaved: (visit: Visit, print: boolean) => void }
const none: VisitSuggestions = { medicines: [], frequencies: [], durations: [] };
export default function VisitForm({ patientId, existing, initial, appointments, practitioners, allergies, onBusy, onClose, onSaved }: Props) {
  const { t, i18n } = useTranslation(), id = useId();
  const nextKey = useRef(initial.medicines.length);
  const [draft, setDraft] = useState(initial), [rows, setRows] = useState(() => initial.medicines.map((value, key) => ({ key, value })));
  const [suggestions, setSuggestions] = useState(none), [busy, setBusy] = useState(false), [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    // Suggestions only speed up typing, so the form works without them.
    void visitService.suggestions().then((result) => { if (current) setSuggestions(result); }).catch(() => undefined);
    return () => { current = false; };
  }, []);
  const change = (patch: Partial<VisitDraft>) => { setDraft((previous) => ({ ...previous, ...patch })); setError(""); };
  const edit = (key: number, patch: Partial<Medicine>) => { setRows((previous) => previous.map((row) => row.key === key ? { ...row, value: { ...row.value, ...patch } } : row)); setError(""); };
  const date = new Intl.DateTimeFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", { dateStyle: "medium", timeStyle: "short" });
  // The stored doctor stays selectable after being deactivated.
  const doctors = practitioners.filter((item) => item.isActive || item.id === draft.practitionerId);
  const keepsDoctor = !!existing && !existing.practitionerId;
  async function save(print: boolean) {
    const complete = { ...draft, medicines: rows.map((row) => row.value) };
    const issue = visitIssue(complete, localCivilDate(existing?.visitedAt ?? new Date().toISOString()), keepsDoctor);
    if (issue) { setError(t(`clinic.visits.errors.${issue}`)); return; }
    setBusy(true); onBusy(true); setError("");
    try { onSaved(await visitService.save(visitInput(patientId, complete), existing), print); }
    catch (failure) { setError(visitError(failure, t)); }
    finally { setBusy(false); onBusy(false); }
  }
  return <div className="max-h-160 space-y-5 overflow-y-auto p-6 text-theme-sm text-gray-700 dark:text-gray-300">
    <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t(existing ? "clinic.visits.edit" : "clinic.visits.new")}</h2>
    <div className="grid gap-4 sm:grid-cols-2">
      <SelectField id={`${id}-appointment`} label={t("clinic.billing.visit")} value={draft.appointmentId ?? ""} disabled={busy} onChange={(value) => { const appointment = appointments.find((item) => item.id === value); change({ appointmentId: value || null, ...(appointment ? { practitionerId: appointment.practitionerId } : {}) }); }} options={[{ value: "", label: t("clinic.billing.noVisit") }, ...appointments.map((item) => ({ value: item.id, label: `${date.format(new Date(item.startsAt))} — ${practitioners.find((doctor) => doctor.id === item.practitionerId)?.displayName ?? "—"}` }))]} />
      <SelectField id={`${id}-doctor`} label={t("clinic.billing.doctor")} value={draft.practitionerId ?? ""} disabled={busy} onChange={(value) => change({ practitionerId: value || null })} options={[{ value: "", label: keepsDoctor ? existing!.practitionerName : t("clinic.visits.chooseDoctor") }, ...doctors.map((item) => ({ value: item.id, label: item.displayName }))]} />
    </div>
    {(["complaint", "diagnosis"] as const).map((field) => <div key={field}><Label htmlFor={`${id}-${field}`}>{t(`clinic.visits.${field}`)}</Label><TextArea id={`${id}-${field}`} rows={2} placeholder="" value={draft[field]} disabled={busy} onChange={(value) => change({ [field]: value })} /></div>)}
    <section className="space-y-3">
      <h3 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">{t("clinic.visits.prescription")}</h3>
      <div className="-mx-5"><AllergyBanner {...allergies} /></div>
      <p className="text-gray-500 dark:text-gray-400">{t("clinic.visits.noChecks")}</p>
      {(["medicines", "frequencies", "durations"] as const).map((list) => <datalist key={list} id={`${id}-${list}`}>{suggestions[list].map((value) => <option key={value} value={value} />)}</datalist>)}
      {rows.map(({ key, value }, index) => <fieldset key={key} disabled={busy} className="grid items-end gap-3 rounded-lg border border-gray-200 p-3 sm:grid-cols-6 dark:border-gray-700">
        <legend className="px-1 font-medium">{t("clinic.visits.medicineNumber", { number: index + 1 })}</legend>
        <div className="sm:col-span-4"><Label htmlFor={`${id}-medicine-${key}`}>{t("clinic.visits.medicine")}</Label><Input id={`${id}-medicine-${key}`} dir="auto" list={`${id}-medicines`} autoComplete="off" maxLength={200} value={value.medicine} onChange={(event) => edit(key, { medicine: event.target.value })} /></div>
        <div className="sm:col-span-2"><Label htmlFor={`${id}-dose-${key}`}>{t("clinic.visits.dose")}</Label><Input id={`${id}-dose-${key}`} dir="auto" autoComplete="off" maxLength={100} value={value.dose} onChange={(event) => edit(key, { dose: event.target.value })} /></div>
        <div className="sm:col-span-3"><Label htmlFor={`${id}-frequency-${key}`}>{t("clinic.visits.frequency")}</Label><Input id={`${id}-frequency-${key}`} dir="auto" list={`${id}-frequencies`} autoComplete="off" maxLength={100} value={value.frequency} onChange={(event) => edit(key, { frequency: event.target.value })} /></div>
        <div className="sm:col-span-3"><Label htmlFor={`${id}-duration-${key}`}>{t("clinic.visits.duration")}</Label><Input id={`${id}-duration-${key}`} dir="auto" list={`${id}-durations`} autoComplete="off" maxLength={100} value={value.duration} onChange={(event) => edit(key, { duration: event.target.value })} /></div>
        <div className="sm:col-span-5"><Label htmlFor={`${id}-instructions-${key}`}>{t("clinic.visits.instructions")}</Label><Input id={`${id}-instructions-${key}`} dir="auto" autoComplete="off" maxLength={300} value={value.instructions} onChange={(event) => edit(key, { instructions: event.target.value })} /></div>
        <button type="button" className="h-11 font-medium text-error-600 disabled:opacity-50 dark:text-error-400" aria-label={t("clinic.visits.removeMedicine", { number: index + 1 })} onClick={() => setRows(rows.filter((row) => row.key !== key))}>{t("clinic.billing.remove")}</button>
      </fieldset>)}
      <Button type="button" size="sm" variant="outline" disabled={busy || rows.length >= 30} onClick={() => setRows([...rows, { key: ++nextKey.current, value: emptyMedicine() }])}>{t("clinic.visits.addMedicine")}</Button>
    </section>
    <div><Label htmlFor={`${id}-advice`}>{t("clinic.visits.advice")}</Label><TextArea id={`${id}-advice`} rows={2} placeholder="" value={draft.advice} disabled={busy} onChange={(advice) => change({ advice })} /></div>
    <div className="sm:w-1/2"><Label htmlFor={`${id}-followUp`}>{t("clinic.visits.followUp")}</Label><Input id={`${id}-followUp`} type="date" value={draft.followUpOn ?? ""} disabled={busy} onChange={(event) => change({ followUpOn: event.target.value || null })} /></div>
    <div><Label htmlFor={`${id}-notes`}>{t("clinic.visits.notes")}</Label><TextArea id={`${id}-notes`} rows={2} placeholder="" value={draft.notes} disabled={busy} onChange={(notes) => change({ notes })} /></div>
    <ErrorText>{error}</ErrorText>
    <div className="flex flex-wrap justify-end gap-3"><Button type="button" variant="outline" disabled={busy} onClick={onClose}>{t("clinic.actions.cancel")}</Button><Button type="button" variant="outline" disabled={busy} onClick={() => void save(false)}>{t(busy ? "clinic.actions.saving" : "clinic.actions.save")}</Button><Button type="button" disabled={busy} onClick={() => void save(true)}>{t("clinic.visits.saveAndPrint")}</Button></div>
  </div>;
}
