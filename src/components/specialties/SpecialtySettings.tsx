import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Checkbox from "@/components/form/input/Checkbox";
import { useAuth } from "@/features/auth/AuthProvider";
import { catalogue, sameSelection, specialtyService, specialtyError, type SpecialtyInput, type SpecialtySelection, type SpecialtyPreview } from "@/features/specialties";
import SpecialtySelect from "./SpecialtySelect";

export default function SpecialtySettings() {
  const { user } = useAuth();
  // Identity/role changes discard any response from the previous session's panel.
  return <SpecialtySettingsContent key={`${user?.id}:${user?.role}`} editable={user?.role === "admin"} />;
}
function SpecialtySettingsContent({ editable }: { editable: boolean }) {
  const { t } = useTranslation();
  const [loaded, setLoaded] = useState<SpecialtySelection | null>(null);
  const [draft, setDraft] = useState<SpecialtyInput>({ primary: "", additional: [] });
  const [preview, setPreview] = useState<SpecialtyPreview | null>(null);
  const [busy, setBusy] = useState(false), [error, setError] = useState(""), [saved, setSaved] = useState(false);
  const mounted = useRef(false);
  const generation = useRef(0);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => {
    if (loaded) return;
    const request = ++generation.current;
    let cancelled = false;
    void specialtyService.get().then((result) => {
      if (!cancelled && request === generation.current) { setLoaded(result); setDraft({ primary: result.primary, additional: result.additional }); }
    }).catch((failure) => { if (!cancelled && request === generation.current) setError(specialtyError(failure, t)); });
    return () => { cancelled = true; };
  }, [t, loaded]);
  function change(input: SpecialtyInput) { setDraft(input); setPreview(null); setSaved(false); setError(""); }
  async function reload() {
    const request = ++generation.current;
    setBusy(true); setPreview(null); setError(""); setSaved(false);
    try {
      const result = await specialtyService.get();
      if (mounted.current && request === generation.current) { setLoaded(result); setDraft({ primary: result.primary, additional: result.additional }); }
    } catch (failure) { if (mounted.current && request === generation.current) setError(specialtyError(failure, t)); }
    finally { if (mounted.current && request === generation.current) setBusy(false); }
  }
  async function review() {
    if (!loaded) return;
    setBusy(true); setError(""); setSaved(false); setPreview(null);
    try { const result = await specialtyService.preview(draft, loaded.revision); if (mounted.current) setPreview(result); }
    catch (failure) { if (mounted.current) setError(specialtyError(failure, t)); }
    finally { if (mounted.current) setBusy(false); }
  }
  async function confirm() {
    if (!preview || !loaded) return;
    setBusy(true); setError("");
    try {
      const result = await specialtyService.save(draft, preview.revision);
      if (mounted.current) { setLoaded(result); setPreview(null); setSaved(true); }
    } catch (failure) { if (mounted.current) { setError(specialtyError(failure, t)); setPreview(null); } }
    finally { if (mounted.current) setBusy(false); }
  }
  const unchanged = loaded !== null && sameSelection(draft, loaded);
  function formLabel(id: string) { return t(catalogue.forms.find((form) => form.id === id)!.label); }
  function measurementLabel(id: string) { return t(catalogue.measurements.find((field) => field.key === id)!.label); }
  return <section className="max-w-3xl space-y-5 text-theme-sm text-gray-700 dark:text-gray-300">
    <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">{t("clinic.specialties.ui.title")}</h2>
    <p>{t("clinic.specialties.ui.help")}</p>
    <p>{t("clinic.specialties.ui.addSuggestion")}</p>
    {!loaded && !error ? <p role="status">{t("clinic.specialties.ui.loading")}</p> : !loaded ? <Button type="button" variant="outline" onClick={() => void reload()} disabled={busy}>{t("clinic.specialties.ui.reload")}</Button> : <>
      <SpecialtySelect id="settings-specialty" value={draft.primary} disabled={busy || !editable} onChange={(primary) => change({ primary, additional: draft.additional.filter((id) => id !== primary) })} />
      <fieldset disabled={busy || !editable} className="space-y-3">
        <legend className="mb-3 font-medium">{t("clinic.specialties.ui.additional")}</legend>
        <div className="grid gap-3 sm:grid-cols-2">{catalogue.specialties.filter((item) => item.id !== draft.primary).map((item) => {
          const checked = draft.additional.includes(item.id);
          return <Checkbox key={item.id} label={t(item.label)} checked={checked} disabled={busy || !editable || (!checked && draft.additional.length >= 5)} onChange={(selected) => change({ ...draft, additional: selected ? [...draft.additional, item.id] : draft.additional.filter((id) => id !== item.id) })} />;
        })}</div>
      </fieldset>
      {editable && <div className="flex flex-wrap gap-3"><Button type="button" onClick={() => void review()} disabled={busy || unchanged}>{t("clinic.specialties.ui.preview")}</Button><Button type="button" variant="outline" onClick={() => void reload()} disabled={busy}>{t("clinic.specialties.ui.reload")}</Button></div>}
      {editable && unchanged && !saved && <p className="text-gray-500 dark:text-gray-400">{t("clinic.specialties.ui.unchanged")}</p>}
      {preview && <div className="space-y-4 rounded-xl border border-gray-200 p-4 dark:border-gray-700">
        <h3 className="font-semibold">{t("clinic.specialties.ui.willAppear")}</h3>
        {preview.added.length ? <ul className="list-inside list-disc">{preview.added.map((id) => <li key={id}>{formLabel(id)}</li>)}</ul> : <p>{t("clinic.specialties.ui.none")}</p>}
        <h3 className="font-semibold">{t("clinic.specialties.ui.willHide")}</h3>
        {preview.hidden.length ? <ul className="list-inside list-disc">{preview.hidden.map((form) => <li key={form.formId}>{formLabel(form.formId)} — {t("clinic.specialties.ui.kept", { count: form.recordCount })}</li>)}</ul> : <p>{t("clinic.specialties.ui.none")}</p>}
        <h3 className="font-semibold">{t("clinic.specialties.ui.measurementsAdded")}</h3>
        <p>{preview.addedMeasurements.length ? preview.addedMeasurements.map(measurementLabel).join(t("clinic.specialties.ui.separator")) : t("clinic.specialties.ui.none")}</p>
        <h3 className="font-semibold">{t("clinic.specialties.ui.measurementsHidden")}</h3>
        <p>{preview.hiddenMeasurements.length ? preview.hiddenMeasurements.map(measurementLabel).join(t("clinic.specialties.ui.separator")) : t("clinic.specialties.ui.none")}</p>
        <p>{t("clinic.specialties.ui.confirmHelp")}</p>
        <Button type="button" onClick={() => void confirm()} disabled={busy}>{t("clinic.specialties.ui.confirm")}</Button>
      </div>}
    </>}
    {error && <p role="alert" className="rounded-lg bg-error-50 p-3 text-error-700 dark:bg-error-500/10 dark:text-error-300">{error}</p>}
    {saved && <p role="status" className="rounded-lg bg-success-50 p-3 text-success-700 dark:bg-success-500/10 dark:text-success-300">{t("clinic.specialties.ui.saved")}</p>}
  </section>;
}
