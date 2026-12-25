import OneTimeSecret from "@/components/private-notes/OneTimeSecret";
import SecretForm from "@/components/private-notes/SecretForm";
import { Modal } from "@/components/ui/modal";
import { privateNotesService } from "@/features/private-notes";
import type { StaffMember } from "@/features/staff";
import { useState } from "react";
import { useTranslation } from "react-i18next";

type AccessCodeModalProps = { isOpen: boolean; staffMember: StaffMember | null; onClose: () => void };

function AccessCode({ staffMember, onClose }: Omit<AccessCodeModalProps, "isOpen">) {
  const { t } = useTranslation();
  const [code, setCode] = useState<string | null>(null);
  const issue = async (password: string) => {
    if (!staffMember) return;
    await privateNotesService.unlock(password);
    try {
      setCode(await privateNotesService.issueCode(staffMember.id));
    } finally {
      await privateNotesService.lock();
    }
  };
  return (
    <div className="p-6 sm:p-8">
      <h2 className="pe-12 text-title-sm font-semibold text-gray-800 dark:text-white/90">{t("clinic.privateNotes.issueCode")}</h2>
      {code ? (
        <OneTimeSecret value={code} description={t("clinic.privateNotes.codeDescription", { name: staffMember?.displayName ?? "" })} onDone={onClose} />
      ) : (
        <>
          <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">{t("clinic.privateNotes.issueCodeDescription", { name: staffMember?.displayName ?? "" })}</p>
          <SecretForm submitLabel="clinic.privateNotes.issueCode" onSubmit={issue} />
        </>
      )}
    </div>
  );
}

export default function AccessCodeModal(props: AccessCodeModalProps) {
  const { t } = useTranslation();
  return <Modal isOpen={props.isOpen} onClose={props.onClose} closeLabel={t("common.close")} className="max-w-xl"><AccessCode key={props.staffMember?.id ?? "none"} {...props} /></Modal>;
}
