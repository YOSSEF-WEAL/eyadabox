import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { catalogue } from "@/features/specialties/catalogue";
import type { CatalogueForm, SpecialtySelection } from "@/features/specialties/types";
import { clinicalService, clinicalError, type ClinicalRecord } from "@/features/clinical";
import { formIssues, issueText, startingRows } from "@/features/clinical/issues";
import { draftValues, encodedValues, formLabel, formSuggestions } from "@/features/clinical/values";
import { localMeasurementTime, measurementInstant } from "@/features/medical/domain/dates";
import { measurementPayload } from "@/features/medical/domain/extended";
import type { Appointment } from "@/features/appointments";
import GenericFields, { selectClass } from "./GenericFields";
import EyeTable from "./EyeTable";
import { isEyePair } from "@/features/clinical/calculations";
interface Props { patientId: string; template: CatalogueForm; selection: SpecialtySelection; existing?: ClinicalRecord; initialValues?: Record<string, unknown>; courses: ClinicalRecord[]; appointments: Appointment[]; onClose: () => void; onSaved: () => void; onBusy: (busy: boolean) => void }
export default function ClinicalEditor({ patientId, template, selection, existing, initialValues = {}, courses, appointments, onClose, onSaved, onBusy }: Props) {
  const { t, i18n } = useTranslation(), id = useId();
  const linkable = courses.filter((c) => template.course?.forms.includes(c.templateId));
  const [values, setValues] = useState(() => draftValues(template.fields, existing?.values ?? { ...startingRows(template.fields), ...Object.fromEntries(template.fields.filter((f) => f.default !== undefined).map((f) => [f.key, f.default])), ...initialValues }));
  const [original] = useState(() => existing?.recordedAt ?? new Date().toISOString());
  const [time, setTime] = useState(() => template.kind === "course" ? existing?.startedOn ?? localMeasurementTime(original).slice(0, 10) : localMeasurementTime(original).slice(0, 16));
  const [status, setStatus] = useState<"open" | "closed">(existing?.status ?? "open"), [ended, setEnded] = useState(existing?.endedOn ?? "");
  const [course, setCourse] = useState(() => existing?.courseId ?? (linkable.length === 1 && template.course?.required ? linkable[0].id : "")), [appointment, setAppointment] = useState(existing?.appointmentId ?? "");
  const [measurements, setMeasurements] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false), [error, setError] = useState(""), [issues, setIssues] = useState<string[]>([]);
  const suggestions = formSuggestions(template, selection);
  const missingCourse = !!template.course?.required && !existing && !linkable.length;
  async function save() {
    const measured = !existing && Object.values(measurements).some((value) => value.trim());
    const problems = formIssues(template, values, selection, template.kind === "course" ? status : undefined, template.kind === "course" || measured).map((issue) => issueText(issue, t));
    if (!time) problems.unshift(t("clinic.clinical.issues.required", { field: t(template.kind === "course" ? "clinic.clinical.startedOn" : "clinic.clinical.recordedAt") }));
    else if (template.kind === "course" && ended && ended < time) problems.unshift(t("clinic.clinical.issues.endBeforeStart"));
    setIssues(problems); setError("");
    if (problems.length) return;
    setBusy(true); onBusy(true);
    try {
      const valuesJson = JSON.stringify(encodedValues(template.fields, values, existing?.values));
      if (template.kind === "course") await clinicalService.saveCourse({ patientId, templateId: template.id, valuesJson, startedOn: time, endedOn: ended || null, status }, existing);
      else {
        const recordedAt = measurementInstant(time, original);
        await clinicalService.saveEntry({ patientId, templateId: template.id, valuesJson, recordedAt, courseId: course || null, appointmentId: appointment || null, measurement: measured ? measurementPayload(recordedAt, measurements) : null }, existing);
      }
      onSaved();
    } catch (failure) { setError(clinicalError(failure, t)); }
    finally { setBusy(false); onBusy(false); }
  }
  return <div className="max-h-160 space-y-4 overflow-y-auto p-6 text-theme-sm text-gray-700 dark:text-gray-300">
    <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t(formLabel(template, selection))}</h2>
    <p>{t("clinic.clinical.plaintext")}</p>
    <div><Label htmlFor={`${id}-date`}>{t(template.kind === "course" ? "clinic.clinical.startedOn" : "clinic.clinical.recordedAt")}</Label><Input id={`${id}-date`} type={template.kind === "course" ? "date" : "datetime-local"} value={time} onChange={(e) => setTime(e.target.value)} disabled={busy} /></div>
    {template.kind === "course" ? <div className="grid gap-4 sm:grid-cols-2"><div><Label htmlFor={`${id}-status`}>{t("clinic.clinical.status")}</Label><select id={`${id}-status`} className={selectClass} value={status} disabled={busy} onChange={(e) => setStatus(e.target.value as "open" | "closed")}><option value="open">{t("clinic.clinical.open")}</option><option value="closed">{t("clinic.clinical.closed")}</option></select></div>{(status === "closed" || ended) && <div><Label htmlFor={`${id}-ended`}>{t("clinic.clinical.endedOn")}</Label><Input id={`${id}-ended`} type="date" value={ended} disabled={busy} onChange={(e) => setEnded(e.target.value)} /></div>}</div> : <>
      {template.course && <div><Label htmlFor={`${id}-course`}>{t("clinic.clinical.course")}{template.course.required ? " *" : ""}</Label><select id={`${id}-course`} className={selectClass} value={course} disabled={busy} onChange={(e) => setCourse(e.target.value)}><option value="">{t("clinic.clinical.notEntered")}</option>{linkable.map((c) => <option key={c.id} value={c.id}>{t(catalogue.forms.find((f) => f.id === c.templateId)!.label)} — {c.startedOn}</option>)}{existing?.courseId && !courses.some((c) => c.id === existing.courseId) && <option value={existing.courseId}>{t("clinic.clinical.keptCourse")}</option>}</select>{missingCourse && <p className="mt-1 text-error-600 dark:text-error-400">{t("clinic.clinical.courseNeeded", { name: t(catalogue.forms.find((f) => f.id === template.course!.forms[0])!.label) })}</p>}</div>}
      <div><Label htmlFor={`${id}-appointment`}>{t("clinic.clinical.appointment")}</Label><select id={`${id}-appointment`} className={selectClass} value={appointment} disabled={busy} onChange={(e) => setAppointment(e.target.value)}><option value="">{t("clinic.clinical.notEntered")}</option>{appointments.map((a) => <option key={a.id} value={a.id}>{new Date(a.startsAt).toLocaleString(i18n.language === "ar" ? "ar-EG" : "en-GB")}</option>)}</select></div>
    </>}
    {template.id === "vaccination" && <p>{t("clinic.clinical.vaccinationHistoryOnly")}</p>}
    {template.id === "eye_examination" && <EyeTable values={values} onChange={setValues} id={id} disabled={busy} />}
    <GenericFields fields={template.id === "eye_examination" ? template.fields.filter((f) => !isEyePair(f.key)) : template.fields} values={values} existing={existing?.values} onChange={setValues} selection={selection} id={id} disabled={busy} status={status} suggestions={suggestions} />
    {!existing && template.measurements.length > 0 && <fieldset className="space-y-3"><legend className="font-medium">{t("clinic.clinical.measurements")}</legend><p>{t("clinic.clinical.measurementsOptional")} {t("clinic.medical.measurementHint")}</p><div className="grid gap-3 sm:grid-cols-2">{catalogue.measurements.filter((f) => template.measurements.includes(f.key)).map((f) => <div key={f.key}><Label htmlFor={`${id}-m-${f.key}`}>{t(f.label)} ({t(f.unit)})</Label><Input id={`${id}-m-${f.key}`} type="number" dir="ltr" step={.000001} value={measurements[f.key] ?? ""} disabled={busy} onChange={(e) => setMeasurements({ ...measurements, [f.key]: e.target.value })} /></div>)}</div></fieldset>}
    {existing && template.measurements.length > 0 && <p>{t("clinic.clinical.correctMeasurementsSeparately")}</p>}
    {error && <p role="alert" className="rounded-lg bg-error-50 p-3 text-error-700 dark:bg-error-500/10 dark:text-error-300">{error}</p>}
    {issues.length > 0 && <div role="alert" className="rounded-lg bg-error-50 p-3 text-error-700 dark:bg-error-500/10 dark:text-error-300"><p>{t("clinic.clinical.issues.title")}</p><ul className="mt-1 list-inside list-disc">{issues.map((issue) => <li key={issue}>{issue}</li>)}</ul></div>}
    <div className="flex justify-end gap-3"><Button type="button" variant="outline" onClick={onClose} disabled={busy}>{t("clinic.actions.cancel")}</Button><Button type="button" disabled={busy || missingCourse} onClick={() => void save()}>{t("clinic.actions.save")}</Button></div>
  </div>;
}
