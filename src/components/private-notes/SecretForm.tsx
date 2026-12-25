import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { privateNotesErrorKey } from "@/features/private-notes";
import { useId, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";

type SecretFormProps = {
  submitLabel: string;
  withCode?: boolean;
  onSubmit: (password: string, code: string) => Promise<void>;
};

/** Confirms the signed-in user's password, optionally with an access code. */
export default function SecretForm({ submitLabel, withCode = false, onSubmit }: SecretFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setIsSaving(true);
    setError(null);
    try {
      await onSubmit(password, code);
    } catch (submitError) {
      setError(t(privateNotesErrorKey(submitError)));
    } finally {
      setPassword("");
      setIsSaving(false);
    }
  };

  return (
    <form onSubmit={submit} className="mt-4 max-w-md space-y-4">
      {withCode && (
        <div>
          <Label htmlFor={`${id}-code`}>{t("clinic.privateNotes.accessCode")}</Label>
          <Input id={`${id}-code`} dir="ltr" autoComplete="off" spellCheck={false} value={code} onChange={(event) => setCode(event.target.value)} required />
        </div>
      )}
      <div>
        <Label htmlFor={`${id}-password`}>{t("clinic.privateNotes.yourPassword")}</Label>
        <Input id={`${id}-password`} type="password" dir="ltr" autoComplete="current-password" value={password} onChange={(event) => setPassword(event.target.value)} required />
      </div>
      {error && <p role="alert" className="rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">{error}</p>}
      <button type="submit" disabled={isSaving} className="rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50">
        {t(isSaving ? "clinic.actions.saving" : submitLabel)}
      </button>
    </form>
  );
}
