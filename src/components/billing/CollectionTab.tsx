import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { billingError, billingService, formatMoney, type Collection, type CollectionGroup } from "@/features/billing";
import { buildLocalDays, localDate } from "@/features/reports/domain/dateRange";
import { ErrorText } from "./fields";

export default function CollectionTab({ admin }: { admin: boolean }) {
  const { t, i18n } = useTranslation(), id = useId();
  const [range, setRange] = useState(() => ({ from: localDate(), through: localDate(), offset: 0 })), [revision, setRevision] = useState(0);
  const [result, setResult] = useState<{ key: string; data: Collection | null; error: string } | null>(null);
  const key = JSON.stringify([range, revision]);
  useEffect(() => {
    let current = true;
    void Promise.resolve().then(() => {
      // Reception always reads the current day, also when the app stays open past midnight.
      const days = admin ? buildLocalDays(range.from, range.through) : buildLocalDays(localDate(), localDate());
      return billingService.collection(days[0].from, days.at(-1)!.to, range.offset);
    }).then((data) => { if (current) setResult({ key, data, error: "" }); }).catch((failure) => { if (current) setResult({ key, data: null, error: failure instanceof Error && failure.message === "DATA_INVALID" ? t("clinic.reports.invalidRange") : billingError(failure, t) }); });
    return () => { current = false; };
  }, [key, range, admin, t]);
  const data = result?.key === key ? result.data : null, error = result?.key === key ? result.error : "";
  const money = (minor: number) => formatMoney(minor, i18n.language);
  const time = new Intl.DateTimeFormat(i18n.language === "ar" ? "ar-EG" : "en-GB", { dateStyle: "short", timeStyle: "short" });
  const card = "rounded-xl border border-gray-200 p-4 dark:border-gray-800", cell = "p-3 text-start";
  const groups = (title: string, items: CollectionGroup[], name: (label: string | null) => string) => <div className={card}><h3 className="font-semibold text-gray-800 dark:text-white/90">{title}</h3><ul className="mt-2 divide-y divide-gray-100 dark:divide-gray-800">{items.map((item, index) => <li key={index} className="flex justify-between gap-3 py-2"><span>{name(item.label)}</span><span className="font-medium">{money(item.receivedMinor - item.refundedMinor)}</span></li>)}</ul></div>;
  return <div className="space-y-5 text-theme-sm text-gray-700 dark:text-gray-300">
    <div className="flex flex-wrap items-end gap-3">
      {admin ? <>
        <div><Label htmlFor={`${id}-from`}>{t("clinic.reports.from")}</Label><Input id={`${id}-from`} type="date" value={range.from} onChange={(event) => setRange({ ...range, from: event.target.value, offset: 0 })} /></div>
        <div><Label htmlFor={`${id}-through`}>{t("clinic.reports.through")}</Label><Input id={`${id}-through`} type="date" value={range.through} onChange={(event) => setRange({ ...range, through: event.target.value, offset: 0 })} /></div>
      </> : <p>{t("clinic.billing.todayOnly")}</p>}
      <Button type="button" size="sm" variant="outline" onClick={() => setRevision((value) => value + 1)}>{t("clinic.medical.refresh")}</Button>
    </div>
    <ErrorText>{error}</ErrorText>
    {!data ? !error && <p>{t("clinic.actions.loading")}</p> : <>
      <dl className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">{([["net", money(data.receivedMinor - data.refundedMinor)], ["refunded", money(data.refundedMinor)], ["invoiced", `${money(data.invoicedMinor)} (${new Intl.NumberFormat(i18n.language === "ar" ? "ar-EG" : "en-GB").format(data.invoiceCount)})`], ["discounts", money(data.discountMinor)]] as const).map(([name, value]) => <div key={name} className={card}><dt>{t(`clinic.billing.summary.${name}`)}</dt><dd className="mt-1 text-theme-xl font-semibold text-gray-800 dark:text-white/90">{value}</dd></div>)}</dl>
      {data.entries.length === 0 ? <p>{t("clinic.billing.noPayments")}</p> : <>
        <div className="grid gap-4 lg:grid-cols-2">{groups(t("clinic.billing.byMethod"), data.methods, (label) => t(`clinic.billing.methods.${label}`))}{groups(t("clinic.billing.byDoctor"), data.practitioners, (label) => label ?? t("clinic.billing.noDoctor"))}</div>
        <div className="overflow-x-auto rounded-xl border border-gray-200 dark:border-gray-800"><table className="w-full"><thead className="bg-gray-50 dark:bg-white/5"><tr>{["receipt", "time", "patient", "amount", "method", "receivedBy"].map((column) => <th key={column} scope="col" className={`${cell} font-medium`}>{t(`clinic.billing.columns.${column}`)}</th>)}</tr></thead>
          <tbody className="divide-y divide-gray-100 dark:divide-gray-800">{data.entries.map((entry) => <tr key={entry.receiptNumber}><td className={cell}>{entry.receiptNumber}</td><td className={`${cell} whitespace-nowrap`}>{time.format(new Date(entry.paidAt))}</td><td className={cell}><Link className="text-brand-500 dark:text-brand-400" to={`/patients/${entry.patientId}#billing`}>{entry.patientName}</Link></td><td className={`${cell} whitespace-nowrap ${entry.kind === "refund" ? "text-error-600 dark:text-error-400" : ""}`}>{entry.kind === "refund" ? t("clinic.billing.refundAmount", { amount: money(entry.amountMinor) }) : money(entry.amountMinor)}</td><td className={cell}>{t(`clinic.billing.methods.${entry.method}`)}</td><td className={cell}>{entry.receivedBy ?? "—"}</td></tr>)}</tbody></table></div>
        <Pages offset={range.offset} next={data.nextOffset} onChange={(offset) => setRange({ ...range, offset })} />
      </>}
    </>}
  </div>;
}
export function Pages({ offset, next, onChange }: { offset: number; next: number | null; onChange: (offset: number) => void }) {
  const { t } = useTranslation();
  if (!offset && next === null) return null;
  return <div className="flex gap-3"><Button type="button" size="sm" variant="outline" disabled={!offset} onClick={() => onChange(Math.max(0, offset - 50))}>{t("clinic.clinical.previous")}</Button><Button type="button" size="sm" variant="outline" disabled={next === null} onClick={() => onChange(next!)}>{t("clinic.clinical.next")}</Button></div>;
}
