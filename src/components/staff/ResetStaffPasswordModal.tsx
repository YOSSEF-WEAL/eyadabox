import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import { Modal } from "@/components/ui/modal";
import { STAFF_PASSWORD_MIN_LENGTH, type StaffMember } from "@/features/staff";
import { useState } from "react";
import { useTranslation } from "react-i18next";

type ResetStaffPasswordModalProps = {
  isOpen: boolean;
  staffMember: StaffMember | null;
  error: string | null;
  isSaving: boolean;
  onClose: () => void;
  onSave: (password: string) => Promise<void>;
};

function ResetPasswordForm({ staffMember, error, isSaving, onClose, onSave }: Omit<ResetStaffPasswordModalProps, "isOpen">) {
  const { t } = useTranslation();
  const isReset = staffMember?.hasCredentials ?? false;
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  const submit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (password !== confirmation) {
      setLocalError(t("clinic.staff.resetPasswordMismatch"));
      return;
    }
    setLocalError(null);
    await onSave(password);
  };

  const message = localError ?? error;

  return <form onSubmit={submit} className="p-6 sm:p-8">
    <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">{t(isReset ? "clinic.staff.resetPasswordTitle" : "clinic.staff.setPasswordTitle")}</h2>
    <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">{t(isReset ? "clinic.staff.resetPasswordDescription" : "clinic.staff.setPasswordDescription", { name: staffMember?.displayName ?? "" })}</p>
    {isReset && staffMember?.role !== "receptionist" && <p className="mt-2 text-theme-sm text-warning-700 dark:text-warning-400">{t("clinic.privateNotes.resetWarning")}</p>}
    {message && <p className="mt-4 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">{message}</p>}
    <div className="mt-6 grid gap-5">
      <div>
        <Label htmlFor="staff-new-password">{t("clinic.staff.fields.password")}</Label>
        <Input id="staff-new-password" type="password" dir="ltr" autoComplete="new-password" value={password} onChange={(event) => setPassword(event.target.value)} required />
        <p className="mt-1 text-theme-xs text-gray-500 dark:text-gray-400">{t("clinic.staff.fields.passwordHint", { min: STAFF_PASSWORD_MIN_LENGTH })}</p>
      </div>
      <div>
        <Label htmlFor="staff-confirm-password">{t("clinic.staff.fields.passwordConfirm")}</Label>
        <Input id="staff-confirm-password" type="password" dir="ltr" autoComplete="new-password" value={confirmation} onChange={(event) => setConfirmation(event.target.value)} required />
      </div>
    </div>
    <div className="mt-7 flex justify-end gap-3">
      <button type="button" onClick={onClose} className="rounded-lg px-4 py-3 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5">{t("clinic.actions.cancel")}</button>
      <button type="submit" disabled={isSaving} className="rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50">{t(isSaving ? "clinic.actions.saving" : "clinic.staff.savePassword")}</button>
    </div>
  </form>;
}

export default function ResetStaffPasswordModal(props: ResetStaffPasswordModalProps) {
  const { t } = useTranslation();
  return <Modal isOpen={props.isOpen} onClose={props.onClose} closeLabel={t("common.close")} className="max-w-xl"><ResetPasswordForm key={props.staffMember?.id ?? "none"} {...props} /></Modal>;
}
