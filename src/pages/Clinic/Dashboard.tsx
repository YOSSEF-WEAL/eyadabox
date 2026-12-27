import PageMeta from "@/components/common/PageMeta";
import BackupWarning from "@/components/settings/BackupWarning";
import {
  appointmentService,
  type DashboardAppointments,
} from "@/features/appointments";
import {
  todayRange,
  dashboardMetrics,
} from "@/features/appointments/domain/periods";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
import { CalenderIcon, CheckCircleIcon, GroupIcon, TimeIcon } from "@/icons";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

export default function Dashboard() {
  const { t, i18n } = useTranslation();
  const [data, setData] = useState<DashboardAppointments>({
    today: [],
    next: [],
    registeredPatients: 0,
  });
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const requests = useRef(new LatestRequest());
  const load = useCallback(() => {
    return requests.current.run(
      () => appointmentService.dashboard(todayRange()),
      (result) => {
        setError(null);
        setData(result);
      },
      () => setError(t("clinic.dashboard.loadError")),
      () => setIsLoading(false),
    );
  }, [t]);

  useEffect(() => {
    void load();
    const guard = requests.current;
    return () => guard.cancel();
  }, [load]);

  const metrics = useMemo(() => {
    return dashboardMetrics(data.today, data.registeredPatients);
  }, [data]);
  const nextAppointments = data.next;

  const formatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { weekday: "short", hour: "numeric", minute: "2-digit" },
  );
  const metricCards = [
    { key: "todayAppointments", Icon: CalenderIcon },
    { key: "waitingPatients", Icon: TimeIcon },
    { key: "completedVisits", Icon: CheckCircleIcon },
    { key: "newPatients", Icon: GroupIcon },
  ] as const;

  return (
    <>
      <PageMeta
        title={`${t("clinic.dashboard.title")} | Clinic Desk`}
        description={t("clinic.dashboard.description")}
      />
      <div className="mb-6">
        <h1 className="text-title-md font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.dashboard.title")}
        </h1>
        <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.dashboard.description")}
        </p>
      </div>

      <BackupWarning />
      {error && (
        <p className="mb-6 rounded-lg bg-error-50 p-3 text-theme-sm text-error-600 dark:bg-error-500/15 dark:text-error-400">
          {error}
        </p>
      )}
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {metricCards.map(({ key, Icon }) => (
          <article
            key={key}
            className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/3"
          >
            <div className="flex size-11 items-center justify-center rounded-xl bg-brand-50 text-brand-500 dark:bg-brand-500/15 dark:text-brand-400">
              <Icon className="size-5" />
            </div>
            <p className="mt-5 text-theme-sm text-gray-500 dark:text-gray-400">
              {t(`clinic.dashboard.${key}`)}
            </p>
            <p className="mt-1 text-title-sm font-semibold text-gray-800 dark:text-white/90">
              {isLoading ? "—" : metrics[key]}
            </p>
          </article>
        ))}
      </div>

      <section className="mt-6 rounded-2xl border border-gray-200 bg-white p-5 md:p-6 dark:border-gray-800 dark:bg-white/3">
        <h2 className="text-theme-xl font-semibold text-gray-800 dark:text-white/90">
          {t("clinic.dashboard.nextAppointments")}
        </h2>
        {isLoading ? (
          <p className="py-14 text-center text-theme-sm text-gray-500 dark:text-gray-400">
            {t("clinic.actions.loading")}
          </p>
        ) : nextAppointments.length === 0 ? (
          <div className="py-14 text-center">
            <h3 className="text-theme-sm font-semibold text-gray-800 dark:text-white/90">
              {t("clinic.dashboard.emptyScheduleTitle")}
            </h3>
            <p className="mx-auto mt-2 max-w-md text-theme-sm text-gray-500 dark:text-gray-400">
              {t("clinic.dashboard.emptyScheduleDescription")}
            </p>
          </div>
        ) : (
          <div className="mt-5 divide-y divide-gray-100 dark:divide-gray-800">
            {nextAppointments.map((appointment) => (
              <div
                key={appointment.id}
                className="flex items-center justify-between gap-4 py-4"
              >
                <div>
                  <p className="text-theme-sm font-semibold text-gray-800 dark:text-white/90">
                    {appointment.patientName}
                  </p>
                  <p className="mt-1 text-theme-xs text-gray-500 dark:text-gray-400">
                    {appointment.reason ?? t("clinic.dashboard.noReason")}
                  </p>
                </div>
                <time className="shrink-0 text-end text-theme-sm font-medium text-brand-600 dark:text-brand-400">
                  {formatter.format(new Date(appointment.startsAt))}
                </time>
              </div>
            ))}
          </div>
        )}
      </section>
    </>
  );
}
