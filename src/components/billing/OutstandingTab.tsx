import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { billingError, billingService, formatMoney, type Outstanding } from "@/features/billing";
import { Pages } from "./CollectionTab";
import { ErrorText } from "./fields";

export default function OutstandingTab() {
  const { t, i18n } = useTranslation();
  const [offset, setOffset] = useState(0), [data, setData] = useState<Outstanding | null>(null), [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    void billingService.outstanding(offset).then((result) => { if (current) { setData(result); setError(""); } }).catch((failure) => { if (current) setError(billingError(failure, t)); });
    return () => { current = false; };
  }, [offset, t]);
  const money = (minor: number) => formatMoney(minor, i18n.language);
  return <div className="space-y-4 text-theme-sm text-gray-700 dark:text-gray-300">
    <ErrorText>{error}</ErrorText>
    {!data ? !error && <p>{t("clinic.actions.loading")}</p> : data.patientCount === 0 ? <p>{t("clinic.billing.noDebts")}</p> : <>
      <p className="text-theme-xl font-semibold text-gray-800 dark:text-white/90">{t("clinic.billing.totalOwed", { amount: money(data.totalMinor), patients: new Intl.NumberFormat(i18n.language === "ar" ? "ar-EG" : "en-GB").format(data.patientCount) })}</p>
      <ul className="divide-y divide-gray-100 rounded-xl border border-gray-200 dark:divide-gray-800 dark:border-gray-800">{data.patients.map((patient) => <li key={patient.patientId} className="flex flex-wrap items-center justify-between gap-3 p-4"><div><Link className="font-medium text-brand-500 dark:text-brand-400" to={`/patients/${patient.patientId}#billing`}>{patient.patientName}</Link><p className="text-gray-500 dark:text-gray-400"><bdi dir="ltr">{patient.phone ?? "—"}</bdi></p></div><span className="font-semibold">{money(patient.balanceMinor)}</span></li>)}</ul>
      <Pages offset={offset} next={data.nextOffset} onChange={setOffset} />
    </>}
  </div>;
}
