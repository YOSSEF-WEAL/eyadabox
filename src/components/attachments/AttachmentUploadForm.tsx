import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import {
  attachmentService,
  type AttachmentInput,
} from "@/features/attachments";
import { categories } from "@/features/attachments/domain/validation";
import { attachmentErrorKey } from "@/features/attachments/domain/errors";
import { localDate } from "@/features/reports/domain/dateRange";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import Button from "@/components/ui/button/Button";
interface Props {
  patientId: string;
  appointments: { id: string; startsAt: string }[];
  onUploaded: () => void;
  onClose: () => void;
  onBusyChange: (busy: boolean) => void;
}
export default function AttachmentUploadForm({
  patientId,
  appointments,
  onUploaded,
  onClose,
  onBusyChange,
}: Props) {
  const { t, i18n } = useTranslation();
  const [form, setForm] = useState<AttachmentInput>({
    patientId,
    appointmentId: null,
    category: "lab",
    title: null,
    fileDate: localDate(new Date()),
  });
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null),
    [cancelled, setCancelled] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    onBusyChange(true);
    setError(null);
    setCancelled(false);
    try {
      const result = await attachmentService.upload(form);
      if (result) onUploaded();
      else setCancelled(true);
    } catch (error) {
      setError(t(attachmentErrorKey(error)));
    } finally {
      setBusy(false);
      onBusyChange(false);
    }
  };
  const date = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium", timeStyle: "short" },
  );
  return (
    <form onSubmit={(e) => void submit(e)} className="space-y-4 p-6 sm:p-8">
      <h3 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
        {t("clinic.attachments.upload")}
      </h3>
      <p className="text-theme-sm text-gray-500 dark:text-gray-400">
        {t("clinic.attachments.allowed")}
      </p>
      {error && (
        <p
          role="alert"
          className="text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      {cancelled && (
        <p
          role="status"
          className="text-theme-sm text-gray-500 dark:text-gray-400"
        >
          {t("clinic.attachments.pickCancelled")}
        </p>
      )}
      <fieldset disabled={busy} className="space-y-4">
        <div>
          <Label htmlFor="attachment-title">
            {t("clinic.attachments.fileTitle")}
          </Label>
          <Input
            id="attachment-title"
            value={form.title ?? ""}
            onChange={(e) => setForm({ ...form, title: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="attachment-category">
            {t("clinic.attachments.category")}
          </Label>
          <select
            id="attachment-category"
            value={form.category}
            onChange={(e) =>
              setForm({
                ...form,
                category: e.target.value as AttachmentInput["category"],
              })
            }
            className="h-11 w-full rounded-lg border border-gray-300 bg-white px-3 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
          >
            {categories.map((category) => (
              <option key={category} value={category}>
                {t(`clinic.attachments.categories.${category}`)}
              </option>
            ))}
          </select>
        </div>
        <div>
          <Label htmlFor="attachment-date">
            {t("clinic.attachments.date")}
          </Label>
          <Input
            id="attachment-date"
            type="date"
            value={form.fileDate}
            onChange={(e) => setForm({ ...form, fileDate: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="attachment-visit">
            {t("clinic.attachments.appointment")}
          </Label>
          <select
            id="attachment-visit"
            value={form.appointmentId ?? ""}
            onChange={(e) =>
              setForm({ ...form, appointmentId: e.target.value || null })
            }
            className="h-11 w-full rounded-lg border border-gray-300 bg-white px-3 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
          >
            <option value="">{t("clinic.attachments.noAppointment")}</option>
            {appointments.map((a) => (
              <option key={a.id} value={a.id}>
                {date.format(new Date(a.startsAt))}
              </option>
            ))}
          </select>
        </div>
      </fieldset>
      <div className="flex justify-end gap-3">
        <Button
          type="button"
          variant="outline"
          disabled={busy}
          onClick={onClose}
        >
          {t("clinic.actions.cancel")}
        </Button>
        <Button type="submit" disabled={busy}>
          {t(
            busy
              ? "clinic.actions.saving"
              : "clinic.attachments.chooseAndUpload",
          )}
        </Button>
      </div>
    </form>
  );
}
