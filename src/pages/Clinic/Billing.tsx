import { useState } from "react";
import { useTranslation } from "react-i18next";
import PageBreadCrumb from "@/components/common/PageBreadCrumb";
import PageMeta from "@/components/common/PageMeta";
import CollectionTab from "@/components/billing/CollectionTab";
import OutstandingTab from "@/components/billing/OutstandingTab";
import ServicesTab from "@/components/billing/ServicesTab";
import { useAuth } from "@/features/auth/AuthProvider";

export default function Billing() {
  const { t } = useTranslation(), { user } = useAuth();
  const admin = user?.role === "admin";
  const tabs = admin ? (["collection", "outstanding", "services"] as const) : (["collection", "outstanding"] as const);
  const [selected, setSelected] = useState<string>("collection");
  const tab = (tabs as readonly string[]).includes(selected) ? selected : "collection";
  return <>
    <PageMeta title={`${t("clinic.billing.title")} | Clinic Desk`} description={t("clinic.billing.description")} />
    <PageBreadCrumb pageTitle={t("clinic.billing.title")} />
    <section className="space-y-5 rounded-2xl border border-gray-200 bg-white p-5 md:p-6 dark:border-gray-800 dark:bg-white/3">
      <div><h1 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t("clinic.billing.title")}</h1><p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.billing.description")}</p></div>
      <div role="tablist" aria-label={t("clinic.billing.title")} className="flex flex-wrap gap-2">{tabs.map((key) => <button key={key} id={`billing-tab-${key}`} type="button" role="tab" aria-selected={tab === key} aria-controls="billing-panel" onClick={() => setSelected(key)} className={`rounded-lg px-4 py-2.5 text-theme-sm font-medium ${tab === key ? "bg-brand-500 text-white" : "text-gray-600 hover:bg-gray-50 dark:text-gray-300 dark:hover:bg-white/5"}`}>{t(`clinic.billing.tabs.${key}`)}</button>)}</div>
      <div id="billing-panel" role="tabpanel" aria-labelledby={`billing-tab-${tab}`}>{tab === "collection" ? <CollectionTab admin={admin} /> : tab === "outstanding" ? <OutstandingTab /> : <ServicesTab />}</div>
    </section>
  </>;
}
