import { useTranslation } from "react-i18next";
import ReportContent from "@/components/reports/ReportContent";
import type {
  PrintJob,
  PrintAppointment,
} from "@/features/printing/domain/types";

export default function PrintDocument({
  job,
  printedAt,
}: {
  job: PrintJob;
  printedAt: string;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const content = job.content;
  const date = (value: string) =>
    new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(
      new Date(`${value}T12:00:00`),
    );
  return (
    <article id="clinic-print-root" dir={i18n.dir()} lang={i18n.language}>
      <header>
        <h1>{job.clinic.clinicName || t("clinic.appName")}</h1>
        <p>
          <bdi>{job.clinic.phone}</bdi>
        </p>
        <p>{job.clinic.address}</p>
        <p>
          {t("clinic.print.printedAt", {
            time: new Intl.DateTimeFormat(locale, {
              dateStyle: "medium",
              timeStyle: "short",
            }).format(new Date(printedAt)),
          })}
        </p>
      </header>
      <h2>{t(`clinic.print.${content.kind}Title`)}</h2>
      {content.kind === "report" && <ReportContent report={content.report} />}
      {content.kind === "schedule" && (
        <>
          <p>
            {date(content.date)} ·{" "}
            {content.practitionerName ?? t("clinic.reports.allPractitioners")}
          </p>
          <AppointmentTable rows={content.appointments} showPatient />
        </>
      )}
      {content.kind === "patient" && (
        <>
          <dl className="grid grid-cols-2 gap-3">
            {(
              [
                ["fullName", content.patient.fullName],
                ["id", content.patient.id],
                ["phone", content.patient.phone],
                [
                  "dateOfBirth",
                  content.patient.dateOfBirth
                    ? date(content.patient.dateOfBirth)
                    : null,
                ],
                [
                  "sex",
                  content.patient.sex
                    ? t(`clinic.patients.sexOptions.${content.patient.sex}`)
                    : null,
                ],
                ["address", content.patient.address],
              ] as const
            ).map(([field, value]) => (
              <div key={field}>
                <dt>
                  {t(
                    field === "id"
                      ? "clinic.print.patientId"
                      : `clinic.patients.fields.${field}`,
                  )}
                </dt>
                <dd>
                  <bdi>{value || "—"}</bdi>
                </dd>
              </div>
            ))}
          </dl>
          {content.patient.archivedAt && <p>{t("clinic.patients.archived")}</p>}
          <h3>{t("clinic.patients.appointmentHistory")}</h3>
          <AppointmentTable rows={content.appointments} showPatient={false} />
        </>
      )}
    </article>
  );
}
function AppointmentTable({
  rows,
  showPatient,
}: {
  rows: PrintAppointment[];
  showPatient: boolean;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const dateTime = new Intl.DateTimeFormat(locale, {
    dateStyle: "short",
    timeStyle: "short",
  });
  const time = new Intl.DateTimeFormat(locale, { timeStyle: "short" });
  const columns = [
    "time",
    ...(showPatient ? ["patient", "phone"] : []),
    "practitioner",
    "status",
    "reason",
  ];
  return (
    <table>
      <thead>
        <tr>
          {columns.map((column) => (
            <th scope="col" key={column}>
              {t(`clinic.print.columns.${column}`)}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.id}>
            <td>
              {/* The schedule heading already shows its date. */}
              {(showPatient ? time : dateTime).format(new Date(row.startsAt))} –{" "}
              {time.format(new Date(row.endsAt))}
            </td>
            {showPatient && (
              <>
                <td>{row.patientName}</td>
                <td className="whitespace-nowrap">
                  <bdi>{row.phone || "—"}</bdi>
                </td>
              </>
            )}
            <td>{row.practitionerName}</td>
            <td>{t(`clinic.appointments.statuses.${row.status}`)}</td>
            <td className="print-reason">{row.reason || "—"}</td>
          </tr>
        ))}
        {rows.length === 0 && (
          <tr>
            <td colSpan={columns.length}>{t("clinic.print.empty")}</td>
          </tr>
        )}
      </tbody>
    </table>
  );
}
