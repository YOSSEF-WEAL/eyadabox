import { useTranslation } from "react-i18next";
import { formatMoney } from "@/features/billing";
import ReportContent from "@/components/reports/ReportContent";
import type {
  PrintJob,
  PrintAppointment,
  PrintReceipt,
  PrintPrescription,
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
      {content.kind === "receipt" && <Receipt receipt={content.receipt} />}
      {content.kind === "prescription" && (
        <Prescription prescription={content.prescription} />
      )}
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
function Prescription({ prescription }: { prescription: PrintPrescription }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const date = new Intl.DateTimeFormat(locale, { dateStyle: "long" });
  const { age } = prescription;
  // Children under two are described in months, newborns in days.
  const ageText = !age
    ? null
    : age.years >= 2
      ? t("clinic.visits.ageYears", { value: age.years })
      : age.years * 12 + age.months > 0
        ? t("clinic.visits.ageMonths", { value: age.years * 12 + age.months })
        : t("clinic.visits.ageDays", { value: age.days });
  return (
    <>
      <p>
        {t("clinic.print.columns.practitioner")}:{" "}
        <bdi className="font-bold">{prescription.practitionerName}</bdi>
        {prescription.practitionerSpecialty && (
          <>
            {" — "}
            <bdi>{prescription.practitionerSpecialty}</bdi>
          </>
        )}
      </p>
      <p>
        {t("clinic.print.columns.patient")}:{" "}
        <bdi className="font-bold">{prescription.patientName}</bdi>
        {ageText && ` — ${t("clinic.visits.age")}: ${ageText}`}
      </p>
      <p>
        {t("clinic.visits.date")}:{" "}
        {date.format(new Date(prescription.visitedAt))}
      </p>
      {prescription.diagnosis && (
        <p className="whitespace-pre-line">
          {t("clinic.visits.diagnosis")}: <bdi>{prescription.diagnosis}</bdi>
        </p>
      )}
      {prescription.medicines.length > 0 && (
        <>
          <h3>{t("clinic.visits.medicines")}</h3>
          <ol className="list-decimal space-y-3 ps-6">
            {prescription.medicines.map((item, index) => (
              <li key={index} className="break-inside-avoid wrap-anywhere">
                <bdi className="font-bold">{item.medicine}</bdi>
                {item.dose && (
                  <>
                    {" — "}
                    <bdi>{item.dose}</bdi>
                  </>
                )}
                {(item.frequency || item.duration) && (
                  <p>
                    {[item.frequency, item.duration]
                      .filter(Boolean)
                      .map((part, position) => (
                        <span key={position}>
                          {position > 0 && " — "}
                          <bdi>{part}</bdi>
                        </span>
                      ))}
                  </p>
                )}
                {item.instructions && (
                  <p>
                    <bdi>{item.instructions}</bdi>
                  </p>
                )}
              </li>
            ))}
          </ol>
        </>
      )}
      {prescription.advice && (
        <>
          <h3>{t("clinic.visits.adviceTitle")}</h3>
          <p className="whitespace-pre-line">{prescription.advice}</p>
        </>
      )}
      {prescription.followUpOn && (
        <p className="mt-4">
          {t("clinic.visits.followUp")}:{" "}
          {date.format(new Date(`${prescription.followUpOn}T12:00:00`))}
        </p>
      )}
      <p className="mt-12">
        {t("clinic.visits.signature")}: ..............................
      </p>
    </>
  );
}
function Receipt({ receipt }: { receipt: PrintReceipt }) {
  const { t, i18n } = useTranslation();
  const money = (minor: number) => formatMoney(minor, i18n.language);
  const date = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "medium", timeStyle: "short" },
  );
  const totals: [string, number][] = [
    ["subtotal", receipt.subtotalMinor],
    ["discount", receipt.discountMinor],
    ["total", receipt.totalMinor],
    ["paid", receipt.paidMinor],
  ];
  // Nothing remains due on a cancelled invoice.
  if (!receipt.cancelled)
    totals.push(["remaining", receipt.totalMinor - receipt.paidMinor]);
  return (
    <>
      <h3>
        {t("clinic.billing.invoiceNumber", { number: receipt.number })}
        {receipt.cancelled && ` — ${t("clinic.billing.states.void")}`}
      </h3>
      <p>{date.format(new Date(receipt.issuedAt))}</p>
      <p>
        {t("clinic.print.columns.patient")}: <bdi>{receipt.patientName}</bdi>
      </p>
      {receipt.practitionerName && (
        <p>
          {t("clinic.print.columns.practitioner")}:{" "}
          <bdi>{receipt.practitionerName}</bdi>
        </p>
      )}
      <table>
        <thead>
          <tr>
            {["service", "quantity", "price", "lineTotal"].map((column) => (
              <th scope="col" key={column}>
                {t(`clinic.billing.${column}`)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {receipt.items.map((item, index) => (
            <tr key={index}>
              <td className="print-reason">{item.description}</td>
              <td>{item.quantity}</td>
              <td>{money(item.unitPriceMinor)}</td>
              <td>{money(item.quantity * item.unitPriceMinor)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <dl>
        {totals.map(([key, value]) => (
          <div key={key} className="flex justify-between">
            <dt>{t(`clinic.billing.${key}`)}</dt>
            <dd>{money(value)}</dd>
          </div>
        ))}
      </dl>
      {receipt.payments.map((payment) => (
        <p key={payment.receiptNumber}>
          {t(`clinic.billing.${payment.kind}Line`, {
            number: payment.receiptNumber,
            amount: money(payment.amountMinor),
            method: t(`clinic.billing.methods.${payment.method}`),
            date: date.format(new Date(payment.paidAt)),
          })}
        </p>
      ))}
      <p>{t("clinic.billing.notTaxInvoice")}</p>
    </>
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
