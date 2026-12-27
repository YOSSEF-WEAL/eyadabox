import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import Button from "@/components/ui/button/Button";
import type { QueueRow, QueueAction } from "@/features/queue";
import { elapsedMinutes } from "@/features/queue/domain/queue";
interface Props {
  kind: "waiting" | "room" | "expected" | "leftOpen";
  rows: QueueRow[];
  now: Date;
  busy: boolean;
  canBill: boolean;
  canRecord: boolean;
  onAction: (row: QueueRow, action: QueueAction, neighbor?: QueueRow) => void;
}
export default function QueueGroup({ kind, rows, now, busy, canBill, canRecord, onAction }: Props) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language === "ar" ? "ar-EG" : "en-GB";
  const date = new Intl.DateTimeFormat(locale, {
      dateStyle: "short",
      timeStyle: "short",
    }),
    number = new Intl.NumberFormat(locale);
  return (
    <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/3">
      <h2 className="text-theme-lg font-semibold text-gray-800 dark:text-white/90">
        {t(`clinic.queue.groups.${kind}`, { count: rows.length })}
      </h2>
      {!rows.length ? (
        <p className="mt-4 text-theme-sm text-gray-500 dark:text-gray-400">
          {t("clinic.queue.empty")}
        </p>
      ) : (
        <ul className="mt-4 space-y-4">
          {rows.map((row, index) => {
            const elapsed = elapsedMinutes(row.arrivedAt,now);
            return (
              <li
                key={row.appointmentId}
                className="rounded-xl border border-gray-200 p-4 dark:border-gray-700"
              >
                <p className="font-semibold text-gray-800 dark:text-white/90">
                  {row.patientName}
                </p>
                <dl className="mt-3 grid gap-3 text-theme-sm sm:grid-cols-3">
                  <div>
                    <dt className="text-gray-500 dark:text-gray-400">
                      {t("clinic.queue.practitioner")}
                    </dt>
                    <dd className="text-gray-700 dark:text-gray-200">
                      {row.practitionerName}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-gray-500 dark:text-gray-400">
                      {t("clinic.queue.scheduled")}
                    </dt>
                    <dd className="text-gray-700 dark:text-gray-200">
                      {date.format(new Date(row.startsAt))}
                    </dd>
                  </div>
                  {(kind === "waiting" || kind === "room") && (
                    <div>
                      <dt className="text-gray-500 dark:text-gray-400">
                        {t("clinic.queue.elapsed")}
                      </dt>
                      <dd className="text-gray-700 dark:text-gray-200">
                        {elapsed === null
                          ? t("clinic.queue.unknownArrival")
                          : t("clinic.queue.minutes", {
                              value: number.format(elapsed),
                            })}
                      </dd>
                    </div>
                  )}
                </dl>
                {row.calledAt && (
                  <p className="mt-2 text-theme-sm text-gray-600 dark:text-gray-300">
                    {t("clinic.queue.calledAt", {
                      time: date.format(new Date(row.calledAt)),
                    })}
                  </p>
                )}
                <div className="mt-4 flex flex-wrap gap-2">
                  {kind === "expected" ? (
                    <Button
                      size="sm"
                      disabled={busy}
                      onClick={() => onAction(row, "arrive")}
                    >
                      {t("clinic.queue.actions.arrive")}
                    </Button>
                  ) : (
                    <>
                      {kind !== "leftOpen" && (
                        <Button
                          size="sm"
                          disabled={busy}
                          onClick={() =>
                            onAction(
                              row,
                              kind === "waiting" ? "call" : "return",
                            )
                          }
                        >
                          {t(
                            `clinic.queue.actions.${kind === "waiting" ? "call" : "return"}`,
                          )}
                        </Button>
                      )}
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={busy}
                        onClick={() => onAction(row, "complete")}
                      >
                        {t("clinic.queue.actions.complete")}
                      </Button>
                      {kind === "waiting" && (
                        <>
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={busy || index === 0}
                            onClick={() => onAction(row, "up", rows[index - 1])}
                          >
                            {t("clinic.queue.actions.up")}
                          </Button>
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={busy || index === rows.length - 1}
                            onClick={() =>
                              onAction(row, "down", rows[index + 1])
                            }
                          >
                            {t("clinic.queue.actions.down")}
                          </Button>
                        </>
                      )}
                    </>
                  )}
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={busy}
                    onClick={() => onAction(row, "no_show")}
                  >
                    {t("clinic.queue.actions.no_show")}
                  </Button>
                  {canRecord && kind !== "expected" && (
                    <Link
                      to={`/patients/${row.patientId}#visits`}
                      className="inline-flex items-center px-2 text-theme-sm font-medium text-brand-500 dark:text-brand-400"
                    >
                      {t("clinic.visits.open")}
                    </Link>
                  )}
                  {canBill && (
                    <Link
                      to={`/patients/${row.patientId}#billing`}
                      className="inline-flex items-center px-2 text-theme-sm font-medium text-brand-500 dark:text-brand-400"
                    >
                      {t("clinic.billing.account")}
                    </Link>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
