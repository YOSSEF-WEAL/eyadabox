import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { billingError, billingService, formatMoney, moneyText, parseMoney, type Service } from "@/features/billing";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { ErrorText } from "./fields";

export default function ServicesTab() {
  const { t, i18n } = useTranslation(), id = useId();
  const [items, setItems] = useState<Service[] | null>(null), [editing, setEditing] = useState<Service | undefined>(), [name, setName] = useState(""), [price, setPrice] = useState("");
  const [busy, setBusy] = useState(false), [error, setError] = useState("");
  const requests = useRef(new LatestRequest());
  const load = useCallback(() => requests.current.run(() => billingService.services(), setItems, (failure) => setError(billingError(failure, t)), () => {}), [t]);
  useEffect(() => { const guard = requests.current; void load(); return () => guard.cancel(); }, [load]);
  const edit = (service?: Service) => { setEditing(service); setName(service?.name ?? ""); setPrice(service ? moneyText(service.priceMinor) : ""); setError(""); };
  async function save(input: { name: string; priceMinor: number; isActive: boolean }, existing?: Service) {
    setBusy(true); setError("");
    try { await billingService.saveService(input, existing); if (!existing || existing.id === editing?.id) edit(); }
    catch (failure) { setError(billingError(failure, t)); }
    finally { setBusy(false); void load(); }
  }
  function submit(event: React.FormEvent) {
    event.preventDefault();
    const priceMinor = parseMoney(price);
    if (!name.trim() || priceMinor === null || priceMinor > 100_000_000) { setError(t("clinic.billing.draftErrors.service")); return; }
    void save({ name: name.trim(), priceMinor, isActive: editing?.isActive ?? true }, editing);
  }
  return <div className="space-y-5 text-theme-sm text-gray-700 dark:text-gray-300">
    <form onSubmit={submit} className="grid items-end gap-3 sm:grid-cols-12">
      <div className="sm:col-span-6"><Label htmlFor={`${id}-name`}>{t("clinic.billing.serviceName")}</Label><Input id={`${id}-name`} value={name} maxLength={200} disabled={busy} onChange={(event) => setName(event.target.value)} /></div>
      <div className="sm:col-span-3"><Label htmlFor={`${id}-price`}>{t("clinic.billing.price")}</Label><Input id={`${id}-price`} inputMode="decimal" dir="ltr" value={price} disabled={busy} onChange={(event) => setPrice(event.target.value)} /></div>
      <div className="flex gap-2 sm:col-span-3"><Button type="submit" size="sm" disabled={busy}>{t(editing ? "clinic.actions.save" : "clinic.actions.add")}</Button>{editing && <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => edit()}>{t("clinic.actions.cancel")}</Button>}</div>
    </form>
    <ErrorText>{error}</ErrorText>
    {!items ? !error && <p>{t("clinic.actions.loading")}</p> : items.length === 0 ? <p>{t("clinic.billing.noServices")}</p> : <ul className="divide-y divide-gray-100 rounded-xl border border-gray-200 dark:divide-gray-800 dark:border-gray-800">{items.map((service) => <li key={service.id} className="flex flex-wrap items-center justify-between gap-3 p-4"><div><p className="font-medium text-gray-800 dark:text-white/90">{service.name}{service.isActive ? "" : ` (${t("clinic.billing.inactive")})`}</p><p>{formatMoney(service.priceMinor, i18n.language)}</p></div><div className="flex gap-2"><Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => edit(service)}>{t("clinic.actions.edit")}</Button><Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => void save({ name: service.name, priceMinor: service.priceMinor, isActive: !service.isActive }, service)}>{t(service.isActive ? "clinic.billing.deactivate" : "clinic.billing.activate")}</Button></div></li>)}</ul>}
  </div>;
}
