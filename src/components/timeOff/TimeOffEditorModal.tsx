import { useEffect, useRef, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Modal } from "@/components/ui/modal";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import Button from "@/components/ui/button/Button";
import {
  timeOffService,
  type TimeOff,
  type PeriodInput,
  type AffectedAppointment,
} from "@/features/timeOff";
import { timeOffErrorKey } from "@/features/timeOff/domain/errors";
import { localDate } from "@/features/reports/domain/dateRange";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";

interface Props {
  isOpen: boolean;
  practitionerId: string;
  record?: TimeOff;
  onClose: () => void;
  onSaved: () => void;
}
function Editor({
  practitionerId,
  record,
  onClose,
  onSaved,
}: Omit<Props, "isOpen">) {
  const { t, i18n } = useTranslation();
  const [input, setInput] = useState<PeriodInput>({
    practitionerId,
    firstDate: record?.firstDate ?? localDate(),
    lastDate: record?.lastDate ?? localDate(),
    reason: record?.reason ?? "",
  });
  const [preview, setPreview] = useState<AffectedAppointment[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const requests = useRef(new LatestRequest());
  useEffect(() => {
    const guard = requests.current;
    return () => guard.cancel();
  }, []);
  const change = (field: keyof PeriodInput, value: string) => {
    requests.current.cancel();
    setBusy(false);
    setPreview(null);
    setError(null);
    setInput((current) => ({ ...current, [field]: value }));
  };
  const review = (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setPreview(null);
    void requests.current.run(
      () => timeOffService.preview(input),
      setPreview,
      () => setError(t("clinic.timeOff.errors.invalid")),
      () => setBusy(false),
    );
  };
  const save = async () => {
    if (!preview || busy) return;
    setBusy(true);
    setError(null);
    try {
      await timeOffService.save(input, preview, record);
      onSaved();
    } catch (error) {
      setError(t(timeOffErrorKey(error)));
      setPreview(null);
    } finally {
      setBusy(false);
    }
  };
  const formatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium", timeStyle: "short" },
  );
  return (
    <div className="p-6 sm:p-8">
      <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
        {t(record ? "clinic.timeOff.edit" : "clinic.timeOff.add")}
      </h2>
      <p className="mt-2 text-theme-sm text-gray-500 dark:text-gray-400">
        {t("clinic.timeOff.inclusiveHint")}
      </p>
      {error && (
        <p
          role="alert"
          className="mt-4 text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      <form onSubmit={review} className="mt-5 space-y-4">
        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <Label htmlFor="time-off-first">
              {t("clinic.timeOff.firstDate")}
            </Label>
            <Input
              id="time-off-first"
              type="date"
              value={input.firstDate}
              onChange={(e) => change("firstDate", e.target.value)}
              required
              disabled={busy}
            />
          </div>
          <div>
            <Label htmlFor="time-off-last">
              {t("clinic.timeOff.lastDate")}
            </Label>
            <Input
              id="time-off-last"
              type="date"
              value={input.lastDate}
              onChange={(e) => change("lastDate", e.target.value)}
              required
              disabled={busy}
            />
          </div>
        </div>
        <div>
          <Label htmlFor="time-off-reason">{t("clinic.timeOff.reason")}</Label>
          <Input
            id="time-off-reason"
            value={input.reason}
            onChange={(e) => change("reason", e.target.value)}
            disabled={busy}
          />
        </div>
        <Button disabled={busy}>
          {t(busy ? "clinic.actions.loading" : "clinic.timeOff.preview")}
        </Button>
      </form>
      {preview && (
        <div className="mt-5 space-y-3">
          <h3 className="font-medium text-gray-800 dark:text-white/90">
            {t("clinic.timeOff.affectedCount", { count: preview.length })}
          </h3>
          <p className="text-theme-sm text-gray-600 dark:text-gray-300">
            {t("clinic.timeOff.noAutomaticChanges")}
          </p>
          <ul className="max-h-60 space-y-2 overflow-auto text-theme-sm text-gray-700 dark:text-gray-200">
            {preview.map((a) => (
              <li
                key={a.id}
                className="rounded-lg border border-gray-200 p-3 dark:border-gray-700"
              >
                <span className="font-medium">{a.patientName}</span>
                <span className="block">
                  {formatter.format(new Date(a.startsAt))} —{" "}
                  {formatter.format(new Date(a.endsAt))}
                </span>
                <span>{t(`clinic.appointments.statuses.${a.status}`)}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className="mt-6 flex justify-end gap-3">
        <Button variant="outline" disabled={busy} onClick={onClose}>
          {t("clinic.actions.cancel")}
        </Button>
        <Button disabled={busy || preview === null} onClick={() => void save()}>
          {t("clinic.timeOff.confirmSave")}
        </Button>
      </div>
    </div>
  );
}
export default function TimeOffEditorModal(props: Props) {
  const { t } = useTranslation();
  return (
    <Modal
      isOpen={props.isOpen}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      className="max-w-2xl"
    >
      <Editor key={props.record?.id ?? "new"} {...props} />
    </Modal>
  );
}
