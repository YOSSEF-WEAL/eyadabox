import AppointmentFormModal from "@/components/appointments/AppointmentFormModal";
import ClinicAppointmentsCalendar from "@/components/appointments/ClinicAppointmentsCalendar";
import PrintScheduleControls from "@/components/printing/PrintScheduleControls";
import PageBreadCrumb from "@/components/common/PageBreadCrumb";
import PageMeta from "@/components/common/PageMeta";
import {
  appointmentService,
  OUTSIDE_WORKING_HOURS_CODE,
  TIME_OFF_CODE,
  type Appointment,
  type AppointmentRow,
  type AppointmentRange,
  type AppointmentSaveOptions,
  type AppointmentStatus,
  type SaveAppointmentInput,
} from "@/features/appointments";
import { patientService, type Patient } from "@/features/patients";
import {
  practitionerService,
  type Practitioner,
} from "@/features/practitioners";
import { clinicSettingsService } from "@/features/settings";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { timeOffService, type TimeOff } from "@/features/timeOff";
import { localDate } from "@/features/reports/domain/dateRange";
import { seriesService } from "@/features/series";
import { seriesErrorKey } from "@/features/series/domain/errors";
import { useModal } from "@/hooks/useModal";
import { PencilIcon, PlusIcon } from "@/icons";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useLocation, useSearchParams } from "react-router";

type DraftTimes = { startsAt: string; endsAt: string } | null;

const appointmentStatuses: AppointmentStatus[] = [
  "scheduled",
  "confirmed",
  "arrived",
  "completed",
  "no_show",
  "cancelled",
];

function makeDraftTimes(
  defaultAppointmentMinutes: number,
  start?: Date,
  end?: Date,
  allDay = false,
): DraftTimes {
  const startsAt = start ? new Date(start) : new Date();
  if (!start || allDay) startsAt.setHours(9, 0, 0, 0);
  const endsAt = end && !allDay ? new Date(end) : new Date(startsAt);
  if (!end || allDay)
    endsAt.setMinutes(endsAt.getMinutes() + defaultAppointmentMinutes);
  return { startsAt: startsAt.toISOString(), endsAt: endsAt.toISOString() };
}

export default function Appointments() {
  const { t, i18n } = useTranslation();
  const [searchParams] = useSearchParams();
  // The location key lets the same notification be followed twice.
  const { key: locationKey } = useLocation();
  const focusDate = searchParams.get("date");
  const { isOpen, openModal, closeModal } = useModal();
  const [appointments, setAppointments] = useState<AppointmentRow[]>([]);
  const [timeOff, setTimeOff] = useState<TimeOff[]>([]);
  const [range, setRange] = useState<AppointmentRange | null>(null);
  const [loadedRange, setLoadedRange] = useState<AppointmentRange | null>(null);
  const [revision, setRevision] = useState(0);
  const [patients, setPatients] = useState<Patient[]>([]);
  const [practitioners, setPractitioners] = useState<Practitioner[]>([]);
  const [selected, setSelected] = useState<Appointment | null>(null);
  const [draftTimes, setDraftTimes] = useState<DraftTimes>(null);
  const [practitionerFilter, setPractitionerFilter] = useState("all");
  const [statusFilter, setStatusFilter] = useState<AppointmentStatus | "all">(
    "all",
  );
  const [defaultAppointmentMinutes, setDefaultAppointmentMinutes] =
    useState(30);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isLoading, setIsLoading] = useState(true);

  const filteredAppointments = useMemo(
    () =>
      appointments.filter(
        (appointment) =>
          (practitionerFilter === "all" ||
            appointment.practitionerId === practitionerFilter) &&
          (statusFilter === "all" || appointment.status === statusFilter),
      ),
    [appointments, practitionerFilter, statusFilter],
  );

  const requests = useRef(new LatestRequest());
  const load = useCallback(() => {
    if (!range) return Promise.resolve();
    return requests.current.run(
      () =>
        Promise.all([
          appointmentService.range(range),
          practitionerService.listIncludingInactive(),
          clinicSettingsService.get(),
          timeOffService.list({
            from: localDate(new Date(range.from)),
            through: localDate(new Date(Date.parse(range.to) - 1)),
          }),
        ]),
      ([appointmentData, practitionerData, settings, timeOff]) => {
        setError(null);
        setAppointments(appointmentData);
        setTimeOff(timeOff);
        setLoadedRange(range);
        setPractitioners(practitionerData);
        setDefaultAppointmentMinutes(settings.defaultAppointmentMinutes);
      },
      () => setError(t("clinic.appointments.loadError")),
      () => setIsLoading(false),
    );
  }, [range, t]);

  useEffect(() => {
    void load();
    const guard = requests.current;
    return () => guard.cancel();
  }, [load, revision]);

  const changeRange = useCallback(
    (next: AppointmentRange) => {
      if (range?.from === next.from && range.to === next.to) return;
      requests.current.cancel();
      setIsLoading(true);
      setRange(next);
    },
    [range],
  );

  const editRequests = useRef(new LatestRequest());
  useEffect(() => {
    const guard = editRequests.current;
    return () => guard.cancel();
  }, []);
  const openAdd = (start?: Date, end?: Date, allDay?: boolean) => {
    editRequests.current.cancel();
    const show = (patient: Patient | null) => {
      setPatients(patient ? [patient] : []);
      setSelected(null);
      setDraftTimes(
        makeDraftTimes(defaultAppointmentMinutes, start, end, allDay),
      );
      setError(null);
      openModal();
    };
    const patientId = searchParams.get("patientId");
    if (!patientId) {
      show(null);
      return;
    }
    void editRequests.current.run(
      () => patientService.findById(patientId),
      (patient) => {
        // A stale or archived link must not block booking someone else.
        show(patient && !patient.archivedAt ? patient : null);
      },
      () => setError(t("clinic.appointments.loadError")),
      () => {},
    );
  };
  const openEdit = (appointment: AppointmentRow) => {
    void editRequests.current.run(
      async () => {
        const fullAppointment = await appointmentService.findById(
          appointment.id,
        );
        if (!fullAppointment) throw new Error("DATA_NOT_FOUND");
        const patient = await patientService.findById(
          fullAppointment.patientId,
        );
        if (!patient) throw new Error("DATA_NOT_FOUND");
        return [fullAppointment, patient] as const;
      },
      ([fullAppointment, patient]) => {
        setPatients([patient]);
        setSelected(fullAppointment);
        setDraftTimes(null);
        setError(null);
        openModal();
      },
      () => setError(t("clinic.appointments.loadError")),
      () => {},
    );
  };

  const save = async (
    input: SaveAppointmentInput,
    options?: AppointmentSaveOptions,
  ) => {
    setIsSaving(true);
    setError(null);
    try {
      if (selected)
        await appointmentService.update(selected.id, input, options);
      else await appointmentService.create(input, options);
      requests.current.cancel();
      setIsLoading(true);
      setRevision((value) => value + 1);
      closeModal();
    } catch (saveError) {
      const message = saveError instanceof Error ? saveError.message : "";
      setError(
        message === "PATIENT_ARCHIVED"
          ? t("clinic.appointments.archivedPatientError")
          : message === "APPOINTMENT_CONFLICT" ||
              message ===
                "This practitioner already has an appointment in that time slot."
            ? t("clinic.appointments.conflictError")
            : message === OUTSIDE_WORKING_HOURS_CODE
              ? t("clinic.appointments.outsideHoursError")
              : message === TIME_OFF_CODE
                ? t("clinic.timeOff.bookingError")
                : message.startsWith("SERIES_")
                  ? t(seriesErrorKey(message))
                  : message || t("clinic.appointments.saveError"),
      );
    } finally {
      setIsSaving(false);
    }
  };

  const formatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium", timeStyle: "short" },
  );
  const seriesSaved = () => {
    requests.current.cancel();
    setIsLoading(true);
    setRevision((v) => v + 1);
    closeModal();
  };
  const cancelSeries = async (scope: "this" | "later") => {
    if (!selected) return;
    setIsSaving(true);
    setError(null);
    try {
      const count = await seriesService.cancel(
        selected.id,
        selected.updatedAt,
        selected.status,
        scope,
      );
      setNotice(t("clinic.series.cancelledCount", { count }));
      seriesSaved();
    } catch (error) {
      setError(
        t(
          seriesErrorKey(
            error instanceof Error ? error.message : "SERIES_STALE",
          ),
        ),
      );
    } finally {
      setIsSaving(false);
    }
  };
  const periodFormatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium" },
  );

  return (
    <>
      <PageMeta
        title={`${t("clinic.modules.appointments.title")} | Clinic Desk`}
        description={t("clinic.modules.appointments.description")}
      />
      <PageBreadCrumb pageTitle={t("clinic.modules.appointments.title")} />

      <div className="mb-6 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <h1 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
            {t("clinic.modules.appointments.title")}
          </h1>
          <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">
            {t("clinic.modules.appointments.description")}
          </p>
        </div>
        <button
          type="button"
          onClick={() => openAdd()}
          className="inline-flex items-center justify-center gap-2 rounded-lg bg-brand-500 px-4 py-3 text-theme-sm font-medium text-white hover:bg-brand-600"
        >
          <PlusIcon className="size-4" />
          {t("clinic.appointments.addAppointment")}
        </button>
      </div>

      <PrintScheduleControls />
      {notice && (
        <p
          role="status"
          className="mb-4 text-theme-sm text-success-700 dark:text-success-400"
        >
          {notice}
        </p>
      )}

      {error && !isOpen && (
        <p
          role="alert"
          className="mb-4 text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      {isLoading && (
        <p
          role="status"
          className="mb-4 text-theme-sm text-gray-500 dark:text-gray-400"
        >
          {t("clinic.actions.loading")}
        </p>
      )}
      <>
        <section className="mb-6 rounded-2xl border border-gray-200 bg-white p-4 sm:p-5 dark:border-gray-800 dark:bg-white/3">
          <div className="grid gap-4 sm:grid-cols-2">
            <label className="text-theme-sm font-medium text-gray-700 dark:text-gray-300">
              <span className="mb-2 block">
                {t("clinic.appointments.filters.practitioner")}
              </span>
              <select
                value={practitionerFilter}
                onChange={(event) => setPractitionerFilter(event.target.value)}
                className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-theme-sm text-gray-800 shadow-theme-xs dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
              >
                <option value="all">
                  {t("clinic.appointments.filters.allPractitioners")}
                </option>
                {practitioners.map((practitioner) => (
                  <option key={practitioner.id} value={practitioner.id}>
                    {practitioner.displayName}
                  </option>
                ))}
              </select>
            </label>
            <label className="text-theme-sm font-medium text-gray-700 dark:text-gray-300">
              <span className="mb-2 block">
                {t("clinic.appointments.filters.status")}
              </span>
              <select
                value={statusFilter}
                onChange={(event) =>
                  setStatusFilter(
                    event.target.value as AppointmentStatus | "all",
                  )
                }
                className="h-11 w-full rounded-lg border border-gray-300 bg-transparent px-4 text-theme-sm text-gray-800 shadow-theme-xs dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
              >
                <option value="all">
                  {t("clinic.appointments.filters.allStatuses")}
                </option>
                {appointmentStatuses.map((status) => (
                  <option key={status} value={status}>
                    {t(`clinic.appointments.statuses.${status}`)}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </section>

        <ClinicAppointmentsCalendar
          appointments={filteredAppointments}
          timeOff={timeOff.filter(
            (p) =>
              practitionerFilter === "all" ||
              p.practitionerId === practitionerFilter,
          )}
          focusDate={focusDate}
          focusKey={locationKey}
          onRangeChange={changeRange}
          defaultAppointmentMinutes={defaultAppointmentMinutes}
          onCreateAt={(start, end, allDay) => openAdd(start, end, allDay)}
          onEdit={openEdit}
        />

        <section className="mt-6 overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/3">
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
              {t("clinic.appointments.listTitle")}
            </h2>
            <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">
              {loadedRange
                ? t("clinic.appointments.shownPeriod", {
                    // The stored end is exclusive; people read the last day shown.
                    period: periodFormatter.formatRange(
                      new Date(loadedRange.from),
                      new Date(Date.parse(loadedRange.to) - 1),
                    ),
                  })
                : t("clinic.appointments.listDescription")}
            </p>
          </div>
          <div className="overflow-x-auto">
            <table className="min-w-full">
              <thead className="border-b border-gray-100 dark:border-gray-800">
                <tr>
                  {["patient", "practitioner", "time", "status", "actions"].map(
                    (column) => (
                      <th
                        key={column}
                        className="px-5 py-3 text-start text-theme-xs font-medium text-gray-500 dark:text-gray-400"
                      >
                        {t(`clinic.appointments.columns.${column}`)}
                      </th>
                    ),
                  )}
                </tr>
              </thead>
              <tbody className="divide-y divide-gray-100 dark:divide-gray-800">
                {filteredAppointments.map((appointment) => (
                  <tr key={appointment.id}>
                    <td className="px-5 py-4 text-theme-sm font-medium text-gray-800 dark:text-white/90">
                      {appointment.patientName}
                      {appointment.seriesId && (
                        <span className="ms-2 rounded-full bg-brand-50 px-2 py-1 text-theme-xs text-brand-600 dark:bg-brand-500/15 dark:text-brand-400">
                          {t("clinic.series.badge")}
                        </span>
                      )}
                    </td>
                    <td className="px-5 py-4 text-theme-sm text-gray-600 dark:text-gray-300">
                      {appointment.practitionerName}
                    </td>
                    <td className="px-5 py-4 text-theme-sm text-gray-600 dark:text-gray-300">
                      {formatter.format(new Date(appointment.startsAt))}
                    </td>
                    <td className="px-5 py-4">
                      <span className="rounded-full bg-brand-50 px-2.5 py-1 text-theme-xs font-medium text-brand-600 dark:bg-brand-500/15 dark:text-brand-400">
                        {t(
                          `clinic.appointments.statuses.${appointment.status}`,
                        )}
                      </span>
                    </td>
                    <td className="px-5 py-4">
                      <button
                        type="button"
                        onClick={() => openEdit(appointment)}
                        className="inline-flex items-center gap-2 rounded-lg px-3 py-2 text-theme-sm font-medium text-brand-500 hover:bg-brand-50 dark:text-brand-400 dark:hover:bg-brand-500/15"
                      >
                        <PencilIcon className="size-4" />
                        {t("clinic.actions.edit")}
                      </button>
                    </td>
                  </tr>
                ))}
                {filteredAppointments.length === 0 && (
                  <tr>
                    <td
                      colSpan={5}
                      className="px-5 py-12 text-center text-theme-sm text-gray-500 dark:text-gray-400"
                    >
                      {t("clinic.appointments.noResults")}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </section>
      </>

      <AppointmentFormModal
        isOpen={isOpen}
        appointment={selected}
        initialPatientId={selected ? undefined : patients[0]?.id}
        initialStartsAt={draftTimes?.startsAt}
        initialEndsAt={draftTimes?.endsAt}
        patients={patients}
        practitioners={practitioners}
        error={error}
        isSaving={isSaving}
        onClose={closeModal}
        onSave={save}
        onSeriesSaved={seriesSaved}
        onCancelSeries={selected?.seriesId ? cancelSeries : undefined}
      />
    </>
  );
}
