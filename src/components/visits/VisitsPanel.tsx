import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useLocation } from "react-router";
import Button from "@/components/ui/button/Button";
import { Modal } from "@/components/ui/modal";
import { ErrorText } from "@/components/billing/fields";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import type { Appointment } from "@/features/appointments";
import { localCivilDate } from "@/features/clinical/calculations";
import type { Practitioner } from "@/features/practitioners";
import { printingService } from "@/features/printing";
import { visitError, visitService, type Medicine, type Visit, type VisitPage } from "@/features/visits";
import { emptyMedicine, type VisitDraft } from "@/features/visits/draft";
import { useClinicPrint } from "@/hooks/useClinicPrint";
import { useModal } from "@/hooks/useModal";
import VisitCard from "./VisitCard";
import VisitForm, { type AllergyState } from "./VisitForm";

/** Shown to administrators and doctors only; the parent keys it by session. */
export default function VisitsPanel({ patientId, appointments, practitioners, allergies }: { patientId: string; appointments: Appointment[]; practitioners: Practitioner[]; allergies: AllergyState }) {
  const { t } = useTranslation(), { hash } = useLocation();
  const [page, setPage] = useState<VisitPage | null>(null), [offset, setOffset] = useState(0);
  const [error, setError] = useState(""), [notice, setNotice] = useState(""), [busy, setBusy] = useState(false), [printing, setPrinting] = useState(false);
  const editor = useModal(), deletion = useModal();
  const [form, setForm] = useState<{ key: number; initial: VisitDraft; existing?: Visit } | null>(null), [target, setTarget] = useState<Visit | null>(null);
  const { print, portal } = useClinicPrint();
  const requests = useRef(new LatestRequest()), section = useRef<HTMLElement>(null);
  const load = useCallback(() => requests.current.run(() => visitService.list(patientId, offset), (result) => { setPage(result); setError(""); }, (failure) => setError(visitError(failure, t)), () => {}), [patientId, offset, t]);
  useEffect(() => { const guard = requests.current; void load(); return () => guard.cancel(); }, [load]);
  const loaded = page !== null;
  useEffect(() => { if (hash === "#visits" && loaded) section.current?.scrollIntoView(); }, [hash, loaded]);
  const open = (initial: VisitDraft, existing?: Visit) => { setForm((previous) => ({ key: (previous?.key ?? 0) + 1, initial, existing })); setNotice(""); editor.openModal(); };
  function start(medicines: Medicine[]) {
    // Today's appointment is offered first when it has no visit yet.
    const today = localCivilDate(new Date().toISOString()), used = new Set(page?.visits.map((visit) => visit.appointmentId));
    const appointment = appointments.find((item) => localCivilDate(item.startsAt) === today && !["cancelled", "no_show"].includes(item.status) && !used.has(item.id));
    const active = practitioners.filter((item) => item.isActive);
    open({ appointmentId: appointment?.id ?? null, practitionerId: appointment?.practitionerId ?? (active.length === 1 ? active[0].id : null), complaint: "", diagnosis: "", advice: "", notes: "", followUpOn: null, medicines });
  }
  async function printVisit(visit: Visit, withDiagnosis: boolean) {
    setPrinting(true); setError("");
    try { await print(await printingService.prescription(visit, withDiagnosis)); } catch { setError(t("clinic.print.error")); } finally { setPrinting(false); }
  }
  function saved(visit: Visit, withPrint: boolean) {
    editor.closeModal(); setNotice(t("clinic.visits.saved"));
    if (offset) setOffset(0); else void load();
    if (withPrint) void printVisit(visit, false);
  }
  async function remove() {
    if (!target) return;
    setBusy(true); setError("");
    try { await visitService.delete(target); setNotice(t("clinic.visits.deleted")); if (offset) setOffset(0); else void load(); }
    catch (failure) { setError(visitError(failure, t)); }
    finally { setBusy(false); deletion.closeModal(); }
  }
  return <section ref={section} id="visits" className="my-6 space-y-4 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300">
    <div className="flex flex-wrap items-center justify-between gap-3"><div><h2 className="text-theme-lg font-semibold text-gray-800 dark:text-gray-200">{t("clinic.visits.title")}</h2><p>{t("clinic.visits.hint")}</p></div><Button type="button" size="sm" disabled={!page} onClick={() => start([emptyMedicine()])}>{t("clinic.visits.new")}</Button></div>
    {notice && <p role="status" className="rounded-lg bg-success-50 p-3 text-success-700 dark:bg-success-500/10 dark:text-success-300">{notice}</p>}
    <ErrorText>{error}</ErrorText>
    {!page ? !error && <p>{t("clinic.actions.loading")}</p> : page.visits.length === 0 ? <p>{t("clinic.visits.empty")}</p> : page.visits.map((visit) => <VisitCard key={`${visit.id}:${visit.revision}`} visit={visit} printing={printing} onPrint={(withDiagnosis) => void printVisit(visit, withDiagnosis)} onEdit={() => open({ appointmentId: visit.appointmentId, practitionerId: visit.practitionerId, complaint: visit.complaint, diagnosis: visit.diagnosis, advice: visit.advice, notes: visit.notes, followUpOn: visit.followUpOn, medicines: visit.medicines }, visit)} onRepeat={() => start(visit.medicines)} onDelete={() => { setTarget(visit); setNotice(""); deletion.openModal(); }} />)}
    {page && (offset > 0 || page.nextOffset !== null) && <div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={!offset} onClick={() => setOffset(Math.max(0, offset - 10))}>{t("clinic.billing.newer")}</Button><Button type="button" size="sm" variant="outline" disabled={page.nextOffset === null} onClick={() => setOffset(page.nextOffset!)}>{t("clinic.billing.older")}</Button></div>}
    <Modal isOpen={editor.isOpen} onClose={() => { if (!busy) editor.closeModal(); }} closeLabel={t("common.close")} className="max-w-4xl">{form && <VisitForm key={form.key} patientId={patientId} existing={form.existing} initial={form.initial} appointments={appointments} practitioners={practitioners} allergies={allergies} onBusy={setBusy} onClose={editor.closeModal} onSaved={saved} />}</Modal>
    <Modal isOpen={deletion.isOpen} onClose={() => { if (!busy) deletion.closeModal(); }} closeLabel={t("common.close")} className="max-w-lg"><div className="space-y-4 p-6"><h3 className="pe-12 font-semibold">{t("clinic.visits.deleteConfirm")}</h3><div className="flex justify-end gap-3"><Button type="button" variant="outline" disabled={busy} onClick={deletion.closeModal}>{t("clinic.actions.cancel")}</Button><Button type="button" disabled={busy} className="bg-error-500 hover:bg-error-600" onClick={() => void remove()}>{t("clinic.visits.delete")}</Button></div></div></Modal>
    {portal}
  </section>;
}
