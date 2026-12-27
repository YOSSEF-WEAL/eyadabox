import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import PageMeta from "@/components/common/PageMeta";
import PageBreadCrumb from "@/components/common/PageBreadCrumb";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import { useAuth } from "@/features/auth/AuthProvider";
import QueueGroup from "@/components/queue/QueueGroup";
import {
  queueService,
  type QueueRow,
  type QueueAction,
} from "@/features/queue";
import { queueGroups, queueAction } from "@/features/queue/domain/queue";
import {
  practitionerService,
  type Practitioner,
} from "@/features/practitioners";
import { useLiveQueue } from "@/hooks/useLiveQueue";
export default function Waiting() {
  const { t, i18n } = useTranslation();
  const { user } = useAuth();
  const canRecord = user?.role === "admin" || user?.role === "doctor";
  const canBill = !!user && user.role !== "doctor";
  const [filter, setFilter] = useState("");
  const [practitioners, setPractitioners] = useState<Practitioner[]>([]),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null);
  const queue = useLiveQueue(filter || null);
  useEffect(() => {
    let active = true;
    practitionerService
      .listIncludingInactive()
      .then((rows) => {
        if (active) setPractitioners(rows);
      })
      .catch(() => {
        if (active) setError(t("clinic.queue.loadError"));
      });
    return () => {
      active = false;
    };
  }, [t]);
  const groups = useMemo(
    () => queueGroups(queue.rows, queue.now),
    [queue.rows, queue.now],
  );
  const act = async (
    row: QueueRow,
    action: QueueAction,
    neighbor?: QueueRow,
  ) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    queue.invalidate();
    try {
      await queueService.act(
        queueAction(row, action, filter || null, neighbor),
      );
    } catch (error) {
      setError(
        t(
          error instanceof Error && error.message === "QUEUE_STALE"
            ? "clinic.queue.stale"
            : "clinic.queue.actionError",
        ),
      );
    } finally {
      await queue.reload();
      setBusy(false);
    }
  };
  return (
    <>
      <PageMeta
        title={`${t("clinic.queue.title")} | Clinic Desk`}
        description={t("clinic.queue.description")}
      />
      <PageBreadCrumb pageTitle={t("clinic.queue.title")} />
      <div className="mb-5 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-title-sm font-semibold text-gray-800 dark:text-white/90">
            {t("clinic.queue.title")}
          </h1>
          <p className="mt-1 text-theme-sm text-gray-500 dark:text-gray-400">
            {new Intl.DateTimeFormat(
              i18n.language === "ar" ? "ar-EG" : "en-GB",
              { dateStyle: "full" },
            ).format(queue.now)}
          </p>
          <p className="mt-2 text-theme-sm text-gray-500 dark:text-gray-400">
            {t("clinic.queue.description")}
          </p>
        </div>
        <Button
          disabled={busy}
          variant="outline"
          onClick={() => void queue.reload()}
        >
          {t("clinic.queue.refresh")}
        </Button>
      </div>
      <div className="mb-5 max-w-sm">
        <Label htmlFor="queue-practitioner">
          {t("clinic.queue.practitioner")}
        </Label>
        <select
          id="queue-practitioner"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          disabled={busy}
          className="h-11 w-full rounded-lg border border-gray-300 bg-white px-4 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
        >
          <option value="">
            {t("clinic.appointments.filters.allPractitioners")}
          </option>
          {practitioners.map((p) => (
            <option key={p.id} value={p.id}>
              {p.displayName}
            </option>
          ))}
        </select>
      </div>
      {(error || queue.failed) && (
        <p
          role="alert"
          className="mb-5 text-theme-sm text-error-600 dark:text-error-400"
        >
          {error ?? t("clinic.queue.loadError")}
        </p>
      )}
      {queue.loading && (
        <p
          role="status"
          className="mb-5 text-theme-sm text-gray-500 dark:text-gray-400"
        >
          {t("clinic.actions.loading")}
        </p>
      )}
      <div className="grid gap-6 lg:grid-cols-2">
        <QueueGroup
          canBill={canBill}
          canRecord={canRecord}
          kind="waiting"
          rows={groups.waiting}
          now={queue.now}
          busy={busy}
          onAction={(...args) => void act(...args)}
        />
        <QueueGroup
          canBill={canBill}
          canRecord={canRecord}
          kind="room"
          rows={groups.room}
          now={queue.now}
          busy={busy}
          onAction={(...args) => void act(...args)}
        />
      </div>
      <div className="mt-6">
        <QueueGroup
          canBill={canBill}
          canRecord={canRecord}
          kind="expected"
          rows={groups.expected}
          now={queue.now}
          busy={busy}
          onAction={(...args) => void act(...args)}
        />
      </div>
      {groups.leftOpen.length > 0 && (
        <details className="mt-6">
          <summary className="cursor-pointer text-theme-sm font-medium text-gray-700 dark:text-gray-200">
            {t("clinic.queue.leftOpenHint", { count: groups.leftOpen.length })}
          </summary>
          <div className="mt-4">
            <QueueGroup
              canBill={canBill}
              canRecord={canRecord}
              kind="leftOpen"
              rows={groups.leftOpen}
              now={queue.now}
              busy={busy}
              onAction={(...args) => void act(...args)}
            />
          </div>
        </details>
      )}
    </>
  );
}
