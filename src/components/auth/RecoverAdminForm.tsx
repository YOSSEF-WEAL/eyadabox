import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { privateNotesErrorKey, privateNotesService } from "@/features/private-notes";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";

type RecoverAdminFormProps = { onBack: () => void; onRecovered: () => void };

/** Sets a new administrator password using the printed private-notes recovery key. */
export default function RecoverAdminForm({ onBack, onRecovered }: RecoverAdminFormProps) {
  const { t } = useTranslation();
  const [username, setUsername] = useState("");
  const [recoveryKey, setRecoveryKey] = useState("");
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (password !== confirmation) {
      setError(t("clinic.auth.errors.passwordMismatch"));
      return;
    }
    setIsSaving(true);
    setError(null);
    try {
      await privateNotesService.recoverAdmin(username, recoveryKey, password);
      onRecovered();
    } catch (cause) {
      setError(t(privateNotesErrorKey(cause)));
      setIsSaving(false);
    }
  };

  return (
    <>
      <h1 className="text-title-md font-semibold text-gray-800 dark:text-white/90">{t("clinic.privateNotes.recoverTitle")}</h1>
      <p className="mt-2 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.privateNotes.recoverDescription")}</p>
      <form className="mt-7 space-y-5" onSubmit={submit}>
        <div>
          <Label htmlFor="recover-username">{t("clinic.auth.username")}</Label>
          <Input id="recover-username" dir="ltr" autoComplete="username" value={username} onChange={(event) => setUsername(event.target.value)} required />
        </div>
        <div>
          <Label htmlFor="recover-key">{t("clinic.privateNotes.recoveryKey")}</Label>
          <Input id="recover-key" dir="ltr" autoComplete="off" spellCheck={false} value={recoveryKey} onChange={(event) => setRecoveryKey(event.target.value)} required />
        </div>
        <div>
          <Label htmlFor="recover-password">{t("clinic.privateNotes.newPassword")}</Label>
          <Input id="recover-password" type="password" dir="ltr" autoComplete="new-password" value={password} onChange={(event) => setPassword(event.target.value)} required />
        </div>
        <div>
          <Label htmlFor="recover-confirmation">{t("clinic.auth.confirmPassword")}</Label>
          <Input id="recover-confirmation" type="password" dir="ltr" autoComplete="new-password" value={confirmation} onChange={(event) => setConfirmation(event.target.value)} required />
        </div>
        {error && <p role="alert" className="rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/10 dark:text-error-300">{error}</p>}
        <button type="submit" disabled={isSaving} className="w-full rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50">{t(isSaving ? "clinic.actions.saving" : "clinic.privateNotes.recover")}</button>
        <button type="button" onClick={onBack} className="w-full rounded-lg px-4 py-3 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5">{t("clinic.privateNotes.backToSignIn")}</button>
      </form>
    </>
  );
}
