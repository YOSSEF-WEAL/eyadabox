import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { billingError, billingService, formatMoney, moneyText, parseMoney, type Invoice, type PaymentMethod } from "@/features/billing";
import { ErrorText, MethodField } from "./fields";

/** Takes a payment on an invoice, or cancels it and returns what was paid. */
export default function InvoiceActionForm({ invoice, action, onClose, onSaved, onBusy }: { invoice: Invoice; action: "pay" | "void"; onClose: () => void; onSaved: (invoice: Invoice) => void; onBusy: (busy: boolean) => void }) {
  const { t, i18n } = useTranslation(), id = useId();
  const remaining = invoice.totalMinor - invoice.paidMinor;
  const [amount, setAmount] = useState(() => moneyText(remaining)), [method, setMethod] = useState<PaymentMethod>("cash"), [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false), [error, setError] = useState("");
  const money = (minor: number) => formatMoney(minor, i18n.language);
  async function save() {
    const amountMinor = parseMoney(amount);
    if (action === "pay" && (!amountMinor || amountMinor > remaining)) { setError(t("clinic.billing.draftErrors.amount", { max: money(remaining) })); return; }
    if (action === "void" && !reason.trim()) { setError(t("clinic.billing.draftErrors.reason")); return; }
    setBusy(true); onBusy(true); setError("");
    try { onSaved(action === "pay" ? await billingService.pay(invoice, { amountMinor: amountMinor!, method }) : await billingService.void(invoice, reason.trim(), invoice.paidMinor > 0 ? method : null)); }
    catch (failure) { setError(billingError(failure, t)); }
    finally { setBusy(false); onBusy(false); }
  }
  return <div className="space-y-5 p-6 text-theme-sm text-gray-700 dark:text-gray-300">
    <h2 className="pe-12 text-theme-xl font-semibold text-gray-800 dark:text-white/90">{t(`clinic.billing.${action}Title`, { number: invoice.number })}</h2>
    {action === "pay" ? <>
      <p>{t("clinic.billing.remaining")}: {money(remaining)}</p>
      <div><Label htmlFor={`${id}-amount`}>{t("clinic.billing.amount")}</Label><Input id={`${id}-amount`} inputMode="decimal" dir="ltr" value={amount} disabled={busy} onChange={(event) => setAmount(event.target.value)} /></div>
    </> : <>
      <p>{invoice.paidMinor > 0 ? t("clinic.billing.voidRefund", { amount: money(invoice.paidMinor) }) : t("clinic.billing.voidUnpaid")}</p>
      <div><Label htmlFor={`${id}-reason`}>{t("clinic.billing.voidReason")}</Label><Input id={`${id}-reason`} value={reason} maxLength={500} disabled={busy} onChange={(event) => setReason(event.target.value)} /></div>
    </>}
    {(action === "pay" || invoice.paidMinor > 0) && <MethodField id={`${id}-method`} label={action === "void" ? t("clinic.billing.refundMethod") : undefined} value={method} disabled={busy} onChange={setMethod} />}
    <ErrorText>{error}</ErrorText>
    <div className="flex justify-end gap-3"><Button type="button" variant="outline" disabled={busy} onClick={onClose}>{t("clinic.billing.back")}</Button><Button type="button" disabled={busy} className={action === "void" ? "bg-error-500 hover:bg-error-600" : ""} onClick={() => void save()}>{t(busy ? "clinic.actions.saving" : `clinic.billing.${action}`)}</Button></div>
  </div>;
}
