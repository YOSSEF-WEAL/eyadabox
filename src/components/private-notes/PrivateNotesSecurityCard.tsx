import OneTimeSecret from "@/components/private-notes/OneTimeSecret";
import SecretForm from "@/components/private-notes/SecretForm";
import { privateNotesErrorKey, privateNotesService, type PrivateNotesStatus } from "@/features/private-notes";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

/** Administrator settings: enable private notes and replace the recovery key. */
export default function PrivateNotesSecurityCard() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<PrivateNotesStatus | null>(null);
  const [recoveryKey, setRecoveryKey] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(
    () =>
      privateNotesService
        .status()
        .then((next) => { setError(null); setStatus(next); })
        .catch((cause) => { setError(t(privateNotesErrorKey(cause))); }),
    [t],
  );
  useEffect(() => { void load(); }, [load]);

  const text = "mt-1 text-theme-sm text-gray-500 dark:text-gray-400";
  return (
    <div className="max-w-3xl">
      <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">{t("clinic.privateNotes.title")}</h2>
      <p className={text}>{t("clinic.privateNotes.settingsDescription")}</p>
      {error && <p role="alert" className="mt-4 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">{error}</p>}
      {recoveryKey ? (
        <OneTimeSecret value={recoveryKey} description={t("clinic.privateNotes.recoveryKeyDescription")} onDone={() => { setRecoveryKey(null); void load(); }} />
      ) : status && !status.enabled ? (
        <SecretForm key="enable" submitLabel="clinic.privateNotes.enable" onSubmit={async (password) => setRecoveryKey(await privateNotesService.enable(password))} />
      ) : status && !status.hasAccess ? (
        <p className="mt-4 text-theme-sm text-gray-600 dark:text-gray-300">{t("clinic.privateNotes.codeNeeded")}</p>
      ) : status ? (
        <>
          <h3 className="mt-6 text-theme-sm font-semibold text-gray-800 dark:text-white/90">{t("clinic.privateNotes.replaceKeyTitle")}</h3>
          <p className={text}>{t("clinic.privateNotes.replaceKeyDescription")}</p>
          <SecretForm key="replace" submitLabel="clinic.privateNotes.replaceKey" onSubmit={async (password) => setRecoveryKey(await privateNotesService.replaceRecoveryKey(password))} />
        </>
      ) : null}
    </div>
  );
}
