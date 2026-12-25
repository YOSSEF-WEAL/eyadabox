import { useState } from "react";
import { useTranslation } from "react-i18next";

type OneTimeSecretProps = { value: string; description: string; onDone: () => void };

/** Shows a secret once. It cannot be displayed again after it is dismissed. */
export default function OneTimeSecret({ value, description, onDone }: OneTimeSecretProps) {
  const { t } = useTranslation();
  const [confirmed, setConfirmed] = useState(false);
  return (
    <div className="mt-4 rounded-xl border border-warning-200 bg-warning-50 p-4 dark:border-warning-900 dark:bg-warning-500/10">
      <p className="text-theme-sm text-gray-700 dark:text-gray-300">{description}</p>
      <p dir="ltr" className="mt-3 rounded-lg bg-white p-3 text-center font-mono text-theme-sm break-all text-gray-800 select-all dark:bg-gray-900 dark:text-white/90">{value}</p>
      <label className="mt-4 flex items-center gap-3 text-theme-sm text-gray-700 dark:text-gray-300">
        <input type="checkbox" checked={confirmed} onChange={(event) => setConfirmed(event.target.checked)} className="size-4 rounded border-gray-300 text-brand-500 focus:ring-brand-500 dark:border-gray-700" />
        {t("clinic.privateNotes.secretSaved")}
      </label>
      <button type="button" disabled={!confirmed} onClick={onDone} className="mt-4 rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50">{t("clinic.privateNotes.done")}</button>
    </div>
  );
}
