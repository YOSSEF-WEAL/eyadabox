import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import PatientPicker from "@/components/patients/PatientPicker";
import { Modal } from "@/components/ui/modal";
import {
  evaluateAppointmentWorkingHours,
  type Appointment,
  type AppointmentSaveOptions,
  type AppointmentStatus,
  type SaveAppointmentInput,
} from "@/features/appointments";
import type { Patient } from "@/features/patients";
import type { Practitioner } from "@/features/practitioners";
import { useTimeOffBooking } from "@/hooks/useTimeOffBooking";
import SeriesBuilder from "@/components/series/SeriesBuilder";
import Button from "@/components/ui/button/Button";
import { seriesInstant } from "@/features/series/domain/dates";
import { useMemo, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";

type Props = {
  isOpen: boolean;
  appointment: Appointment | null;
  initialPatientId?: string;
  initialStartsAt?: string;
  initialEndsAt?: string;
  patients: Patient[];
  practitioners: Practitioner[];
  error: string | null;
  isSaving: boolean;
  onClose: () => void;
  onSeriesSaved?: () => void;
  onCancelSeries?: (scope: "this" | "later") => Promise<void>;
  onSave: (
    input: SaveAppointmentInput,
    options?: AppointmentSaveOptions,
  ) => Promise<void>;
};
const statuses: AppointmentStatus[] = [
  "scheduled",
  "confirmed",
  "arrived",
  "completed",
  "no_show",
  "cancelled",
];

function toLocalDateTimeInput(value: string | undefined): string {
  if (!value) return "";
  const date = new Date(value);
  return new Date(date.getTime() - date.getTimezoneOffset() * 60_000)
    .toISOString()
    .slice(0, 16);
}

function Form({
  appointment,
  initialPatientId,
  initialStartsAt,
  initialEndsAt,
  patients,
  practitioners,
  error,
  isSaving,
  onClose,
  onSave,
  onSeriesSaved,
  onCancelSeries,
}: Omit<Props, "isOpen">) {
  const { t, i18n } = useTranslation();
  const [form, setForm] = useState<SaveAppointmentInput>({
    patientId: appointment?.patientId ?? initialPatientId ?? "",
    practitionerId: appointment?.practitionerId ?? "",
    startsAt: toLocalDateTimeInput(appointment?.startsAt ?? initialStartsAt),
    endsAt: toLocalDateTimeInput(appointment?.endsAt ?? initialEndsAt),
    status: appointment?.status ?? "scheduled",
    reason: appointment?.reason ?? "",
    notes: appointment?.notes ?? "",
  });
  const [selectedPatient, setSelectedPatient] = useState<Patient | null>(
    () =>
      patients.find(
        (patient) =>
          patient.id === (appointment?.patientId ?? initialPatientId),
      ) ?? null,
  );
  const [acknowledgedOutsideHours, setAcknowledgedOutsideHours] =
    useState(false);
  const [seriesMode, setSeriesMode] = useState(false),
    [seriesBusy, setSeriesBusy] = useState(false),
    [cancelScope, setCancelScope] = useState<"this" | "later" | null>(null);
  const canonicalInput = useMemo(() => {
    const start = new Date(form.startsAt),
      end = new Date(form.endsAt);
    if (
      !form.practitionerId ||
      !form.startsAt ||
      !form.endsAt ||
      !Number.isFinite(start.getTime()) ||
      !Number.isFinite(end.getTime()) ||
      start >= end
    )
      return null;
    if (seriesMode) {
      try {
        return {
          ...form,
          startsAt: seriesInstant(form.startsAt, initialStartsAt),
          endsAt: seriesInstant(form.endsAt, initialEndsAt),
        };
      } catch {
        return null;
      }
    }
    return {
      ...form,
      startsAt: start.toISOString(),
      endsAt: end.toISOString(),
    };
  }, [form, seriesMode, initialStartsAt, initialEndsAt]);
  const timeOff = useTimeOffBooking(
    seriesMode ? null : canonicalInput,
    appointment,
    error,
  );

  const practitioner = practitioners.find(
    (item) => item.id === form.practitionerId,
  );
  const outsideWorkingHours = useMemo(() => {
    if (
      form.status === "cancelled" ||
      !practitioner ||
      !form.startsAt ||
      !form.endsAt
    )
      return false;
    const start = new Date(form.startsAt);
    const end = new Date(form.endsAt);
    if (
      Number.isNaN(start.getTime()) ||
      Number.isNaN(end.getTime()) ||
      end.getTime() <= start.getTime()
    )
      return false;
    return !evaluateAppointmentWorkingHours(
      start.toISOString(),
      end.toISOString(),
      practitioner.workingHours,
    ).inside;
  }, [form.status, form.startsAt, form.endsAt, practitioner]);

  const setValue = <Key extends keyof SaveAppointmentInput>(
    key: Key,
    value: SaveAppointmentInput[Key],
  ) => {
    if (key === "practitionerId" || key === "startsAt" || key === "endsAt")
      setAcknowledgedOutsideHours(false);
    if (["practitionerId", "startsAt", "endsAt", "status"].includes(key))
      timeOff.clear();
    setForm((current) => ({ ...current, [key]: value }));
  };
  const save = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (seriesMode) return;
    await onSave(
      {
        ...form,
        startsAt: new Date(form.startsAt).toISOString(),
        endsAt: new Date(form.endsAt).toISOString(),
      },
      {
        acknowledgeOutsideWorkingHours:
          outsideWorkingHours && acknowledgedOutsideHours,
        timeOffAcknowledgement: timeOff.acknowledgement,
      },
    );
  };

  if (cancelScope && appointment?.seriesId && onCancelSeries)
    return (
      <div className="space-y-4 p-6">
        <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.series.cancelTitle")}
        </h2>
        <p className="text-theme-sm text-gray-600 dark:text-gray-300">
          {t("clinic.series.cancelHint")}
        </p>
        {error && (
          <p
            role="alert"
            className="text-theme-sm text-error-600 dark:text-error-400"
          >
            {error}
          </p>
        )}
        <fieldset className="space-y-3" disabled={isSaving}>
          {["this", "later"].map((scope) => (
            <label
              key={scope}
              className="flex items-start gap-3 text-theme-sm text-gray-700 dark:text-gray-200"
            >
              <input
                type="radio"
                name="cancel-series-scope"
                checked={cancelScope === scope}
                onChange={() => setCancelScope(scope as "this" | "later")}
              />
              {t(`clinic.series.cancelScopes.${scope}`)}
            </label>
          ))}
        </fieldset>
        <div className="flex justify-end gap-3">
          <Button
            type="button"
            variant="outline"
            disabled={isSaving}
            onClick={() => setCancelScope(null)}
          >
            {t("clinic.series.backToEdit")}
          </Button>
          <Button
            type="button"
            disabled={isSaving}
            onClick={() => void onCancelSeries(cancelScope)}
          >
            {t("clinic.series.confirmCancel")}
          </Button>
        </div>
      </div>
    );
  return (
    <form onSubmit={save} className="p-6 sm:p-8">
      <fieldset disabled={isSaving || seriesBusy} className="min-w-0">
        <h2 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
          {t(
            appointment
              ? "clinic.appointments.editTitle"
              : "clinic.appointments.addTitle",
          )}
        </h2>
        {error && (
          <p className="mt-4 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">
            {error}
          </p>
        )}
        {!appointment && onSeriesSaved && (
          <label className="mt-4 flex items-center gap-3 text-theme-sm text-gray-700 dark:text-gray-200">
            <input
              type="checkbox"
              checked={seriesMode}
              onChange={(e) => {
                timeOff.clear();
                setSeriesMode(e.target.checked);
                if (
                  e.target.checked &&
                  form.status !== "scheduled" &&
                  form.status !== "confirmed"
                )
                  setValue("status", "scheduled");
              }}
            />
            {t("clinic.series.enable")}
          </label>
        )}
        <div className="mt-6 grid gap-5 sm:grid-cols-2">
          <div>
            <Label>{t("clinic.appointments.fields.patient")}</Label>
            <PatientPicker
              selectedPatient={selectedPatient}
              onSelect={(patient) => {
                setSelectedPatient(patient);
                setValue("patientId", patient.id);
              }}
            />
            <input type="hidden" value={form.patientId} required />
          </div>
          <div>
            <Label htmlFor="appointment-practitioner">
              {t("clinic.appointments.fields.practitioner")}
            </Label>
            <select
              id="appointment-practitioner"
              value={form.practitionerId}
              onChange={(event) =>
                setValue("practitionerId", event.target.value)
              }
              required
              className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-sm text-gray-800 shadow-theme-xs dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
            >
              <option value="">
                {t("clinic.appointments.selectPractitioner")}
              </option>
              {practitioners.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.displayName}
                </option>
              ))}
            </select>
          </div>
          <div>
            <Label htmlFor="appointment-start">
              {t("clinic.appointments.fields.startsAt")}
            </Label>
            <Input
              id="appointment-start"
              type="datetime-local"
              value={form.startsAt}
              onChange={(event) => setValue("startsAt", event.target.value)}
              required
            />
          </div>
          <div>
            <Label htmlFor="appointment-end">
              {t("clinic.appointments.fields.endsAt")}
            </Label>
            <Input
              id="appointment-end"
              type="datetime-local"
              value={form.endsAt}
              onChange={(event) => setValue("endsAt", event.target.value)}
              required
            />
          </div>
          <div>
            <Label htmlFor="appointment-status">
              {t("clinic.appointments.fields.status")}
            </Label>
            <select
              id="appointment-status"
              value={form.status}
              onChange={(event) =>
                setValue("status", event.target.value as AppointmentStatus)
              }
              className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-sm text-gray-800 shadow-theme-xs dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
            >
              {statuses
                .filter((status) =>
                  seriesMode
                    ? status === "scheduled" || status === "confirmed"
                    : !appointment?.seriesId ||
                      status !== "cancelled" ||
                      appointment?.status === "cancelled",
                )
                .map((status) => (
                  <option key={status} value={status}>
                    {t(`clinic.appointments.statuses.${status}`)}
                  </option>
                ))}
            </select>
          </div>
          <div>
            <Label htmlFor="appointment-reason">
              {t("clinic.appointments.fields.reason")}
            </Label>
            <Input
              id="appointment-reason"
              value={form.reason}
              onChange={(event) => setValue("reason", event.target.value)}
            />
          </div>
        </div>
        {!seriesMode && outsideWorkingHours && (
          <div className="mt-5 rounded-xl border border-warning-200 bg-warning-50 p-4 dark:border-warning-500/30 dark:bg-warning-500/10">
            <p className="text-theme-sm font-semibold text-warning-700 dark:text-orange-400">
              {t("clinic.appointments.outsideWorkingHours.title")}
            </p>
            <p className="mt-1 text-theme-sm text-gray-600 dark:text-gray-300">
              {t("clinic.appointments.outsideWorkingHours.description", {
                name: practitioner?.displayName ?? "",
              })}
            </p>
            <label className="mt-3 flex items-start gap-3 text-theme-sm font-medium text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={acknowledgedOutsideHours}
                onChange={(event) =>
                  setAcknowledgedOutsideHours(event.target.checked)
                }
                className="mt-0.5 size-4 rounded border-warning-300 text-warning-500 focus:ring-warning-500 dark:border-warning-500/50"
              />
              {t("clinic.appointments.outsideWorkingHours.acknowledge")}
            </label>
          </div>
        )}
        {!seriesMode &&
          (timeOff.loading || timeOff.failed || timeOff.periods.length > 0) && (
            <div className="mt-5 rounded-xl border border-warning-200 bg-warning-50 p-4 text-theme-sm text-gray-700 dark:border-warning-500/30 dark:bg-warning-500/10 dark:text-gray-200">
              {timeOff.loading ? (
                <p role="status">{t("clinic.timeOff.checking")}</p>
              ) : timeOff.failed ? (
                <>
                  <p role="alert">{t("clinic.timeOff.errors.unavailable")}</p>
                  <button
                    type="button"
                    onClick={timeOff.retry}
                    className="mt-2 text-brand-600 dark:text-brand-400"
                  >
                    {t("clinic.timeOff.reviewAgain")}
                  </button>
                </>
              ) : (
                <>
                  <p className="font-semibold">
                    {t("clinic.timeOff.bookingWarning")}
                  </p>
                  <ul className="my-2 space-y-1">
                    {timeOff.periods.map((period) => (
                      <li key={period.id}>
                        {new Intl.DateTimeFormat(
                          i18n.language === "ar" ? "ar-EG" : "en-GB",
                          { dateStyle: "medium" },
                        ).format(new Date(`${period.firstDate}T12:00:00`))}{" "}
                        —{" "}
                        {new Intl.DateTimeFormat(
                          i18n.language === "ar" ? "ar-EG" : "en-GB",
                          { dateStyle: "medium" },
                        ).format(new Date(`${period.lastDate}T12:00:00`))}
                      </li>
                    ))}
                  </ul>
                  <label className="flex items-start gap-3">
                    <input
                      type="checkbox"
                      checked={timeOff.checked}
                      onChange={(event) =>
                        timeOff.setChecked(event.target.checked)
                      }
                      className="mt-1 size-4 rounded border-warning-300 text-warning-500 dark:border-warning-500/50"
                    />
                    {t("clinic.timeOff.acknowledgeBooking")}
                  </label>
                </>
              )}
            </div>
          )}
      </fieldset>
      {seriesMode &&
        (canonicalInput && canonicalInput.patientId && onSeriesSaved ? (
          <SeriesBuilder
            // Other fields only invalidate the review; reviewed date edits must survive them.
            key={canonicalInput.startsAt}
            base={canonicalInput}
            onSaved={onSeriesSaved}
            onBusyChange={setSeriesBusy}
          />
        ) : (
          <p className="mt-4 text-theme-sm text-gray-500 dark:text-gray-400">
            {t("clinic.series.fillBase")}
          </p>
        ))}
      <div className="mt-7 flex flex-wrap justify-end gap-3">
        {appointment?.seriesId && onCancelSeries && (
          <Button
            type="button"
            variant="outline"
            disabled={isSaving}
            onClick={() => setCancelScope("this")}
          >
            {t("clinic.series.cancelTitle")}
          </Button>
        )}
        <button
          type="button"
          onClick={onClose}
          disabled={isSaving || seriesBusy}
          className="rounded-lg px-4 py-3 text-theme-sm font-medium text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-white/5"
        >
          {t("clinic.actions.cancel")}
        </button>
        {!seriesMode && (
          <button
            type="submit"
            disabled={
              isSaving ||
              timeOff.blocked ||
              (outsideWorkingHours && !acknowledgedOutsideHours)
            }
            className="rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {t(isSaving ? "clinic.actions.saving" : "clinic.actions.save")}
          </button>
        )}
      </div>
    </form>
  );
}

export default function AppointmentFormModal({
  isOpen,
  appointment,
  initialPatientId,
  initialStartsAt,
  initialEndsAt,
  patients,
  practitioners,
  error,
  isSaving,
  onClose,
  onSave,
  onSeriesSaved,
  onCancelSeries,
}: Props) {
  const { t } = useTranslation();
  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      closeLabel={t("common.close")}
      className="max-w-2xl"
    >
      <Form
        key={
          appointment?.id ??
          `${initialPatientId ?? "new"}-${initialStartsAt ?? ""}`
        }
        appointment={appointment}
        initialPatientId={initialPatientId}
        initialStartsAt={initialStartsAt}
        initialEndsAt={initialEndsAt}
        patients={patients}
        practitioners={practitioners}
        error={error}
        isSaving={isSaving}
        onClose={onClose}
        onSave={onSave}
        onSeriesSaved={onSeriesSaved}
        onCancelSeries={onCancelSeries}
      />
    </Modal>
  );
}
