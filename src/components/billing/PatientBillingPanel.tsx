import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useLocation } from "react-router";
import Button from "@/components/ui/button/Button";
import { Modal } from "@/components/ui/modal";
import { useAuth } from "@/features/auth/AuthProvider";
import { billingError, billingService, formatMoney, type Invoice, type PatientAccount } from "@/features/billing";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import type { Appointment } from "@/features/appointments";
import { printingService } from "@/features/printing";
import { useClinicPrint } from "@/hooks/useClinicPrint";
import { useModal } from "@/hooks/useModal";
import { ErrorText } from "./fields";
import InvoiceCard from "./InvoiceCard";
import InvoiceForm from "./InvoiceForm";
import InvoiceActionForm from "./InvoiceActionForm";

interface Props { patientId: string; archived: boolean; appointments: Appointment[]; practitioners: Map<string, string> }
export default function PatientBillingPanel(props: Props) {
  const { user } = useAuth();
  // A session change discards amounts loaded for the previous user.
  return user && user.role !== "doctor" ? <Panel key={`${user.id}:${user.role}:${props.patientId}`} {...props} admin={user.role === "admin"} /> : null;
}
function Panel({ patientId, archived, appointments, practitioners, admin }: Props & { admin: boolean }) {
  const { t, i18n } = useTranslation(), { hash } = useLocation();
  const [account, setAccount] = useState<PatientAccount | null>(null), [offset, setOffset] = useState(0);
  const [error, setError] = useState(""), [notice, setNotice] = useState(""), [busy, setBusy] = useState(false), [printing, setPrinting] = useState(false);
  const creating = useModal(), acting = useModal();
  const [target, setTarget] = useState<{ invoice: Invoice; action: "pay" | "void" } | null>(null), [formKey, setFormKey] = useState(0);
  const { print, portal } = useClinicPrint();
  const requests = useRef(new LatestRequest()), section = useRef<HTMLElement>(null);
  const load = useCallback(() => requests.current.run(() => billingService.patient(patientId, offset), (result) => { setAccount(result); setError(""); }, (failure) => setError(billingError(failure, t)), () => {}), [patientId, offset, t]);
  useEffect(() => { const guard = requests.current; void load(); return () => guard.cancel(); }, [load]);
  const loaded = account !== null;
  useEffect(() => { if (hash === "#billing" && loaded) section.current?.scrollIntoView(); }, [hash, loaded]);
  const saved = (invoice: Invoice, notice: string, close: () => void) => { close(); setNotice(t(`clinic.billing.notices.${notice}`, { number: invoice.number })); if (offset) setOffset(0); else void load(); };
  async function receipt(invoice: Invoice) {
    setPrinting(true); setError("");
    try { await print(await printingService.receipt(invoice)); } catch { setError(t("clinic.print.error")); } finally { setPrinting(false); }
  }
  const open = (invoice: Invoice, action: "pay" | "void") => { setTarget({ invoice, action }); setFormKey((key) => key + 1); setNotice(""); acting.openModal(); };
  const invoiced = new Set((account?.invoices ?? []).flatMap((invoice) => invoice.status === "active" && invoice.appointmentId ? [invoice.appointmentId] : []));
  return <section ref={section} id="billing" className="my-6 space-y-4 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300">
    <div className="flex flex-wrap items-center justify-between gap-3">
      <div><h2 className="text-theme-lg font-semibold text-gray-800 dark:text-gray-200">{t("clinic.billing.account")}</h2>{account && <p className={account.balanceMinor > 0 ? "font-semibold text-error-600 dark:text-error-400" : ""}>{account.balanceMinor > 0 ? t("clinic.billing.owes", { amount: formatMoney(account.balanceMinor, i18n.language) }) : t("clinic.billing.owesNothing")}</p>}</div>
      {!archived && <Button type="button" size="sm" onClick={() => { setFormKey((key) => key + 1); setNotice(""); creating.openModal(); }}>{t("clinic.billing.newInvoice")}</Button>}
    </div>
    {notice && <p role="status" className="rounded-lg bg-success-50 p-3 text-success-700 dark:bg-success-500/10 dark:text-success-300">{notice}</p>}
    <ErrorText>{error}</ErrorText>
    {!account ? !error && <p>{t("clinic.actions.loading")}</p> : account.invoices.length === 0 ? <p>{t("clinic.billing.noInvoices")}</p> : account.invoices.map((invoice) => <InvoiceCard key={invoice.id} invoice={invoice} canVoid={admin} printing={printing} onPay={() => open(invoice, "pay")} onVoid={() => open(invoice, "void")} onPrint={() => void receipt(invoice)} />)}
    {account && (offset > 0 || account.nextOffset !== null) && <div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={!offset} onClick={() => setOffset(Math.max(0, offset - 10))}>{t("clinic.billing.newer")}</Button><Button type="button" size="sm" variant="outline" disabled={account.nextOffset === null} onClick={() => setOffset(account.nextOffset!)}>{t("clinic.billing.older")}</Button></div>}
    <Modal isOpen={creating.isOpen} onClose={() => { if (!busy) creating.closeModal(); }} closeLabel={t("common.close")} className="max-w-4xl"><InvoiceForm key={formKey} patientId={patientId} appointments={appointments} practitioners={practitioners} invoiced={invoiced} onBusy={setBusy} onClose={creating.closeModal} onSaved={(invoice) => saved(invoice, "create", creating.closeModal)} /></Modal>
    <Modal isOpen={acting.isOpen} onClose={() => { if (!busy) acting.closeModal(); }} closeLabel={t("common.close")} className="max-w-lg">{target && <InvoiceActionForm key={formKey} invoice={target.invoice} action={target.action} onBusy={setBusy} onClose={acting.closeModal} onSaved={(invoice) => saved(invoice, target.action, acting.closeModal)} />}</Modal>
    {portal}
  </section>;
}
