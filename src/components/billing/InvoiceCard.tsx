import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import { formatMoney, type Invoice } from "@/features/billing";

export default function InvoiceCard({ invoice, canVoid, printing, onPay, onVoid, onPrint }: { invoice: Invoice; canVoid: boolean; printing: boolean; onPay: () => void; onVoid: () => void; onPrint: () => void }) {
  const { t, i18n } = useTranslation();
  const money = (minor: number) => formatMoney(minor, i18n.language), remaining = invoice.totalMinor - invoice.paidMinor;
  const date = new Intl.DateTimeFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", { dateStyle: "medium", timeStyle: "short" });
  const state = invoice.status === "void" ? "void" : remaining === 0 ? "settled" : invoice.paidMinor > 0 ? "partial" : "unpaid";
  const tone = { void: "bg-gray-100 text-gray-600 dark:bg-white/10 dark:text-gray-300", settled: "bg-success-50 text-success-700 dark:bg-success-500/15 dark:text-success-400", partial: "bg-warning-50 text-warning-700 dark:bg-warning-500/15 dark:text-warning-400", unpaid: "bg-error-50 text-error-700 dark:bg-error-500/15 dark:text-error-400" }[state];
  return <article className="space-y-3 rounded-xl border border-gray-200 p-4 text-theme-sm text-gray-700 dark:border-gray-800 dark:text-gray-300">
    <div className="flex flex-wrap items-center justify-between gap-2"><h3 className="font-semibold text-gray-800 dark:text-white/90">{t("clinic.billing.invoiceNumber", { number: invoice.number })}</h3><span className={`rounded-full px-2.5 py-1 text-theme-xs font-medium ${tone}`}>{t(`clinic.billing.states.${state}`)}</span></div>
    <p>{date.format(new Date(invoice.issuedAt))}{invoice.practitionerName ? ` — ${invoice.practitionerName}` : ""}{invoice.issuedBy ? ` — ${t("clinic.billing.issuedBy", { name: invoice.issuedBy })}` : ""}</p>
    <ul className="divide-y divide-gray-100 dark:divide-gray-800">{invoice.items.map((item, index) => <li key={index} className="flex justify-between gap-3 py-2"><span className="wrap-anywhere">{item.description}{item.quantity > 1 ? ` × ${item.quantity}` : ""}</span><span>{money(item.quantity * item.unitPriceMinor)}</span></li>)}</ul>
    <dl className="grid gap-2 sm:grid-cols-4">{([["discount", invoice.discountMinor], ["total", invoice.totalMinor], ["paid", invoice.paidMinor], ...(invoice.status === "active" ? [["remaining", remaining]] : [])] as [string, number][]).map(([key, value]) => <div key={key}><dt className="text-gray-500 dark:text-gray-400">{t(`clinic.billing.${key}`)}</dt><dd className="font-semibold text-gray-800 dark:text-white/90">{money(value)}</dd></div>)}</dl>
    {invoice.payments.length > 0 && <ul className="space-y-1 text-gray-500 dark:text-gray-400">{invoice.payments.map((payment) => <li key={payment.receiptNumber}>{t(`clinic.billing.${payment.kind}Line`, { number: payment.receiptNumber, amount: money(payment.amountMinor), method: t(`clinic.billing.methods.${payment.method}`), date: date.format(new Date(payment.paidAt)) })}{payment.receivedBy ? ` — ${payment.receivedBy}` : ""}</li>)}</ul>}
    {invoice.voidReason && <p>{t("clinic.billing.voidReason")}: {invoice.voidReason}</p>}
    <div className="flex flex-wrap gap-2">
      {invoice.status === "active" && remaining > 0 && <Button type="button" size="sm" onClick={onPay}>{t("clinic.billing.pay")}</Button>}
      <Button type="button" size="sm" variant="outline" disabled={printing} onClick={onPrint}>{t("clinic.billing.printReceipt")}</Button>
      {canVoid && invoice.status === "active" && <Button type="button" size="sm" variant="outline" onClick={onVoid}>{t("clinic.billing.void")}</Button>}
    </div>
  </article>;
}
