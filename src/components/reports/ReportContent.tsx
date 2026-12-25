import { useTranslation } from "react-i18next";
import type { ClinicReport, Counts } from "@/features/reports";
import { statuses } from "@/features/reports/domain/types";
import { formatRate, reportRates } from "@/features/reports/domain/rates";

export default function ReportContent({ report }: { report: ClinicReport }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const date = (value: string) =>
    new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(
      new Date(`${value}T12:00:00`),
    );
  const rates = reportRates(report.counts);
  const filter = report.practitioners.find(
    (p) => p.id === report.practitionerId,
  );
  return (
    <div className="space-y-6 text-gray-800 dark:text-gray-100">
      <div className="space-y-2 text-theme-sm text-gray-600 dark:text-gray-300">
        <p>
          {t("clinic.reports.range", {
            from: date(report.perDay[0].date),
            to: date(report.perDay.at(-1)!.date),
          })}
        </p>
        <p>
          {t("clinic.reports.practitioner")}:{" "}
          {filter?.displayName ?? t("clinic.reports.allPractitioners")}
        </p>
        <p>{t("clinic.reports.rangeDefinition")}</p>
        <p>{t("clinic.reports.historyDefinition")}</p>
      </div>
      <dl className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <Metric label={t("clinic.reports.total")} value={report.counts.total} />
        <Metric
          label={t("clinic.reports.registeredPatients")}
          value={report.registeredPatients}
        />
        <Metric
          label={t("clinic.reports.completionRate")}
          value={formatRate(rates.completion, locale)}
        />
        <Metric
          label={t("clinic.reports.cancellationRate")}
          value={formatRate(rates.cancellation, locale)}
        />
        <Metric
          label={t("clinic.reports.noShowRate")}
          value={formatRate(rates.noShow, locale)}
        />
      </dl>
      <p className="text-theme-xs text-gray-600 dark:text-gray-400">
        {t("clinic.reports.rateDefinitions")}
      </p>
      <section>
        <h2 className="mb-3 text-lg font-semibold">
          {t("clinic.reports.byStatus")}
        </h2>
        <dl className="grid gap-3 sm:grid-cols-3">
          {statuses.map((status) => (
            <Metric
              key={status}
              label={t(`clinic.appointments.statuses.${status}`)}
              value={report.counts[status]}
            />
          ))}
        </dl>
      </section>
      {report.counts.total === 0 && (
        <p className="text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.reports.empty")}
        </p>
      )}
      <Breakdown
        title={t("clinic.reports.perDay")}
        heading={t("clinic.reports.day")}
        rows={report.perDay.map((d) => ({
          key: d.date,
          name: date(d.date),
          counts: d.counts,
        }))}
      />
      <Breakdown
        title={t("clinic.reports.perPractitioner")}
        heading={t("clinic.reports.practitioner")}
        rows={report.perPractitioner.map((p) => ({
          key: p.id,
          name: `${p.displayName}${p.isActive ? "" : ` (${t("clinic.reports.inactive")})`}`,
          counts: p.counts,
        }))}
      />
    </div>
  );
}
function Metric({ label, value }: { label: string; value: string | number }) {
  return (
    <div className="rounded-lg border border-gray-200 p-3 dark:border-gray-700">
      <dt className="text-theme-xs text-gray-500 dark:text-gray-400">
        {label}
      </dt>
      <dd className="mt-1 text-xl font-semibold text-gray-900 dark:text-white">
        {value}
      </dd>
    </div>
  );
}
function Breakdown({
  title,
  heading,
  rows,
}: {
  title: string;
  heading: string;
  rows: { key: string; name: string; counts: Counts }[];
}) {
  const { t } = useTranslation();
  return (
    <section>
      <h2 className="mb-3 text-lg font-semibold">{title}</h2>
      <div className="overflow-x-auto">
        <table className="w-full text-start text-theme-xs">
          <thead className="bg-gray-50 text-gray-600 dark:bg-gray-800 dark:text-gray-300">
            <tr>
              <th scope="col" className="p-2 text-start">
                {heading}
              </th>
              <th scope="col" className="p-2 text-start">
                {t("clinic.reports.total")}
              </th>
              {statuses.map((s) => (
                <th key={s} scope="col" className="p-2 text-start">
                  {t(`clinic.appointments.statuses.${s}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr
                key={r.key}
                className="border-b border-gray-100 dark:border-gray-800"
              >
                <th scope="row" className="p-2 text-start font-medium">
                  {r.name}
                </th>
                <td className="p-2">{r.counts.total}</td>
                {statuses.map((s) => (
                  <td key={s} className="p-2">
                    {r.counts[s]}
                  </td>
                ))}
              </tr>
            ))}
            {rows.length === 0 && (
              <tr>
                <td colSpan={8} className="p-3">
                  {t("clinic.reports.empty")}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
