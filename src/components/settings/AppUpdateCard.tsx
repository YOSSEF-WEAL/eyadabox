import { appUpdateService, type AvailableUpdate } from "@/features/updates";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

export default function AppUpdateCard() {
  const { t } = useTranslation(); const [update, setUpdate] = useState<AvailableUpdate | null>(null); const [state, setState] = useState<"checking" | "idle" | "downloading" | "error">("checking"); const [progress, setProgress] = useState<number | null>(null);
  const checkForUpdate = useCallback(() => {
    if (!appUpdateService.isSupported()) return;
    return appUpdateService.checkForUpdate()
      .then((available) => { setUpdate(available); setState("idle"); })
      .catch(() => { setState("error"); });
  }, []);
  useEffect(() => { void checkForUpdate(); }, [checkForUpdate]);
  const install = async () => { if (!update) return; setState("downloading"); try { await update.downloadAndInstall((percent) => { setProgress(percent); }); } catch { setState("error"); } };
  return <section className="mt-6 rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/3"><h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">{t("clinic.updates.title")}</h2><p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">{state === "checking" ? t("clinic.updates.checking") : state === "error" ? t("clinic.updates.error") : update ? t("clinic.updates.available", { version: update.version }) : t("clinic.updates.current")}</p>{state === "downloading" && <p className="mt-3 text-theme-sm text-brand-600 dark:text-brand-400">{progress === null ? t("clinic.updates.downloading") : t("clinic.updates.progress", { progress })}</p>}<div className="mt-4 flex gap-3"><button type="button" onClick={() => { setState("checking"); void checkForUpdate(); }} disabled={state === "checking" || state === "downloading"} className="rounded-lg border border-gray-300 px-4 py-2.5 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-white/5">{t("clinic.updates.check")}</button>{update && <button type="button" onClick={() => void install()} disabled={state === "downloading"} className="rounded-lg bg-brand-500 px-4 py-2.5 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:opacity-50">{t("clinic.updates.install")}</button>}</div></section>;
}
