import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { billingError, billingService, formatMoney, moneyText, type Invoice, type Service } from "@/features/billing";
import { draftTotals, invoiceInput, newInvoiceId, type Draft, type DraftLine } from "@/features/billing/domain/invoice";
import type { Appointment } from "@/features/appointments";
import { ErrorText, MethodField, SelectField } from "./fields";

interface Props { patientId: string; appointments: Appointment[]; practitioners: Map<string, string>; invoiced: Set<string>; onClose: () => void; onSaved: (invoice: Invoice) => void; onBusy: (busy: boolean) => void }
export default function InvoiceForm({ patientId, appointments, practitioners, invoiced, onClose, onSaved, onBusy }: Props) {
  const { t, i18n } = useTranslation(), id = useId();
  // One ID for this form: saving again after a lost answer cannot charge twice.
  const [invoiceId] = useState(newInvoiceId);
  const nextKey = useRef(0);
  const [services, setServices] = useState<Service[] | null>(null);
  const [draft, setDraft] = useState<Draft>({ lines: [], discount: "", paid: "", method: "cash", appointmentId: "", practitionerId: "" });
  const [busy, setBusy] = useState(false), [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    void billingService.services().then((items) => { if (current) setServices(items.filter((item) => item.isActive)); }).catch((failure) => { if (current) { setServices([]); setError(billingError(failure, t)); } });
    return () => { current = false; };
  }, [t]);
  const totals = draftTotals(draft);
  const money = (minor: number) => formatMoney(minor, i18n.language);
  const change = (patch: Partial<Draft>) => { setDraft((previous) => ({ ...previous, ...patch })); setError(""); };
  const add = (service?: Service) => change({ lines: [...draft.lines, { key: ++nextKey.current, serviceId: service?.id ?? null, description: service?.name ?? "", quantity: "1", price: service ? moneyText(service.priceMinor) : "" }] });
  const edit = (key: number, patch: Partial<DraftLine>) => change({ lines: draft.lines.map((line) => line.key === key ? { ...line, ...patch } : line) });
  const date = new Intl.DateTimeFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", { dateStyle: "medium", timeStyle: "short" });
  async function save() {
    if (totals.error) { setError(t(`clinic.billing.draftErrors.${totals.error}`)); return; }
    setBusy(true); onBusy(true); setError("");
    try { onSaved(await billingService.create(invoiceInput(invoiceId, patientId, draft))); }
    catch (failure) {
      setError(billingError(failure, t));
      if (failure instanceof Error && failure.message === "BILLING_PRICE_CHANGED") {
        // Show the current prices; the user confirms by saving again.
        const items = await billingService.services().catch(() => null);
        if (items) {
          const active = items.filter((item) => item.isActive);
          setServices(active);
          setDraft((previous) => ({ ...previous, lines: previous.lines.flatMap((line) => { if (!line.serviceId) return [line]; const service = active.find((item) => item.id === line.serviceId); return service ? [{ ...line, description: service.name, price: moneyText(service.priceMinor) }] : []; }) }));
        }
      }
    } finally { setBusy(false); onBusy(false); }
  }
  return <div className="max-h-160 space-y-5 overflow-y-auto p-6 text-theme-sm text-gray-700 dark:text-gray-300">
    <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t("clinic.billing.newInvoice")}</h2>
    <div className="grid gap-4 sm:grid-cols-2">
      <SelectField id={`${id}-visit`} label={t("clinic.billing.visit")} value={draft.appointmentId} disabled={busy} onChange={(appointmentId) => change({ appointmentId })} options={[{ value: "", label: t("clinic.billing.noVisit") }, ...appointments.map((item) => ({ value: item.id, label: `${date.format(new Date(item.startsAt))} — ${practitioners.get(item.practitionerId) ?? "—"}${invoiced.has(item.id) ? ` (${t("clinic.billing.hasInvoice")})` : ""}` }))]} />
      {!draft.appointmentId && <SelectField id={`${id}-doctor`} label={t("clinic.billing.doctor")} value={draft.practitionerId} disabled={busy} onChange={(practitionerId) => change({ practitionerId })} options={[{ value: "", label: t("clinic.billing.noDoctor") }, ...[...practitioners].map(([value, label]) => ({ value, label }))]} />}
    </div>
    <div className="space-y-3">
      <h3 className="font-semibold">{t("clinic.billing.lines")}</h3>
      {services === null ? <p>{t("clinic.actions.loading")}</p> : <div className="flex flex-wrap gap-2">
        {services.map((service) => <Button key={service.id} type="button" size="sm" variant="outline" disabled={busy || draft.lines.length >= 50} onClick={() => add(service)}>{service.name} — {money(service.priceMinor)}</Button>)}
        <Button type="button" size="sm" variant="outline" disabled={busy || draft.lines.length >= 50} onClick={() => add()}>{t("clinic.billing.customLine")}</Button>
      </div>}
      {services?.length === 0 && <p className="text-gray-500 dark:text-gray-400">{t("clinic.billing.noServicesHint")}</p>}
      {draft.lines.map((line, index) => <div key={line.key} className="grid items-end gap-3 rounded-lg border border-gray-200 p-3 sm:grid-cols-12 dark:border-gray-700">
        <div className="sm:col-span-5"><Label htmlFor={`${id}-name-${line.key}`}>{t("clinic.billing.service")}</Label><Input id={`${id}-name-${line.key}`} value={line.description} maxLength={200} disabled={busy || !!line.serviceId} onChange={(event) => edit(line.key, { description: event.target.value })} /></div>
        <div className="sm:col-span-2"><Label htmlFor={`${id}-quantity-${line.key}`}>{t("clinic.billing.quantity")}</Label><Input id={`${id}-quantity-${line.key}`} type="number" dir="ltr" step={1} value={line.quantity} disabled={busy} onChange={(event) => edit(line.key, { quantity: event.target.value })} /></div>
        <div className="sm:col-span-3"><Label htmlFor={`${id}-price-${line.key}`}>{t("clinic.billing.price")}</Label><Input id={`${id}-price-${line.key}`} inputMode="decimal" dir="ltr" value={line.price} disabled={busy || !!line.serviceId} onChange={(event) => edit(line.key, { price: event.target.value })} /></div>
        <div className="sm:col-span-2"><button type="button" className="h-11 font-medium text-error-600 disabled:opacity-50 dark:text-error-400" disabled={busy} aria-label={t("clinic.billing.removeLine", { number: index + 1 })} onClick={() => change({ lines: draft.lines.filter((item) => item.key !== line.key) })}>{t("clinic.billing.remove")}</button></div>
      </div>)}
    </div>
    <div className="grid gap-4 sm:grid-cols-3">
      <div><Label htmlFor={`${id}-discount`}>{t("clinic.billing.discountInput")}</Label><Input id={`${id}-discount`} inputMode="decimal" dir="ltr" value={draft.discount} disabled={busy} onChange={(event) => change({ discount: event.target.value })} /></div>
      <div><Label htmlFor={`${id}-paid`}>{t("clinic.billing.paidNow")}</Label><Input id={`${id}-paid`} inputMode="decimal" dir="ltr" value={draft.paid} disabled={busy} onChange={(event) => change({ paid: event.target.value })} /><button type="button" className="mt-1 text-brand-500 disabled:opacity-50 dark:text-brand-400" disabled={busy || totals.total === 0} onClick={() => change({ paid: moneyText(totals.total) })}>{t("clinic.billing.payAll")}</button></div>
      <MethodField id={`${id}-method`} value={draft.method} disabled={busy} onChange={(method) => change({ method })} />
    </div>
    <dl className="grid grid-cols-3 gap-3 rounded-lg bg-gray-50 p-4 dark:bg-white/5">
      <div><dt>{t("clinic.billing.total")}</dt><dd className="font-semibold text-gray-800 dark:text-white/90">{money(totals.total)}</dd></div>
      <div><dt>{t("clinic.billing.paid")}</dt><dd className="font-semibold text-gray-800 dark:text-white/90">{money(totals.paid)}</dd></div>
      <div><dt>{t("clinic.billing.remaining")}</dt><dd className="font-semibold text-gray-800 dark:text-white/90">{money(Math.max(0, totals.total - totals.paid))}</dd></div>
    </dl>
    <p className="text-gray-500 dark:text-gray-400">{t("clinic.billing.noEditHint")}</p>
    <ErrorText>{error}</ErrorText>
    <div className="flex justify-end gap-3"><Button type="button" variant="outline" disabled={busy} onClick={onClose}>{t("clinic.actions.cancel")}</Button><Button type="button" disabled={busy} onClick={() => void save()}>{t(busy ? "clinic.actions.saving" : "clinic.billing.saveInvoice")}</Button></div>
  </div>;
}
