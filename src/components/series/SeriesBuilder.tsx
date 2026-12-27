import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import Button from "@/components/ui/button/Button";
import Label from "@/components/form/Label";
import Input from "@/components/form/input/InputField";
import type { SaveAppointmentInput } from "@/features/appointments";
import {
  seriesService,
  type DraftVisit,
  type Recurrence,
  type SeriesReview,
} from "@/features/series";
import { generateVisits, toSeriesVisit } from "@/features/series/domain/dates";
import { seriesErrorKey } from "@/features/series/domain/errors";
import { bookingAcknowledgement } from "@/features/timeOff/domain/dates";
import { LatestRequest } from "@/features/appointments/domain/latestRequest";
interface Props {
  base: SaveAppointmentInput;
  onSaved: () => void;
  onBusyChange: (busy: boolean) => void;
}
export default function SeriesBuilder({ base, onSaved, onBusyChange }: Props) {
  const { t, i18n } = useTranslation();
  const [rule, setRule] = useState<Recurrence>({
      unit: "weeks",
      interval: 1,
      count: 2,
    }),
    [drafts, setDrafts] = useState<DraftVisit[]>([]);
  const [preview, setPreview] = useState<{
      key: string;
      rows: SeriesReview[];
    } | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<string | null>(null),
    [failures, setFailures] = useState<{ index: number; code: string }[]>([]);
  const [ackHours, setAckHours] = useState(false),
    [ackTimeOff, setAckTimeOff] = useState(false);
  const requests = useRef(new LatestRequest());
  useEffect(() => {
    const guard = requests.current;
    return () => guard.cancel();
  }, []);
  const active = drafts.filter((d) => d.include),
    duration = Date.parse(base.endsAt) - Date.parse(base.startsAt);
  const built = useMemo(
    () =>
      drafts.map((d) => {
        try {
          return {
            key: d.key,
            visit: toSeriesVisit(
              d,
              duration,
              d.key === 0 ? base.startsAt : undefined,
            ),
            invalid: false,
          };
        } catch {
          return { key: d.key, visit: null, invalid: true };
        }
      }),
    [drafts, duration, base.startsAt],
  );
  const visits = active.map((d) => built.find((b) => b.key === d.key)!.visit),
    valid =
      active.length >= 2 &&
      active.length <= 52 &&
      visits.every((v) => v !== null);
  const key = JSON.stringify([base, visits]),
    current = preview?.key === key ? preview.rows : null;
  const reset = () => {
    requests.current.cancel();
    setPreview(null);
    setAckHours(false);
    setAckTimeOff(false);
    setFailures([]);
    setError(null);
  };
  const changeRule = (value: Recurrence) => {
    reset();
    setRule(value);
    setDrafts([]);
  };
  const markBusy = (value: boolean) => {
    setBusy(value);
    onBusyChange(value);
  };
  const generate = () => {
    reset();
    try {
      setDrafts(generateVisits(base.startsAt, rule));
    } catch (error) {
      setError(
        t(
          seriesErrorKey(
            error instanceof Error ? error.message : "SERIES_RULE_INVALID",
          ),
        ),
      );
    }
  };
  const review = () => {
    if (!valid) return;
    reset();
    markBusy(true);
    void requests.current.run(
      () =>
        seriesService.preview(
          base,
          visits.filter((v) => v !== null),
        ),
      (rows) => setPreview({ key, rows }),
      () => setError(t("clinic.series.errors.failed")),
      () => markBusy(false),
    );
  };
  const needsHours = !!current?.some(
      (r) => r.outsideWorkingHours || r.clockChange,
    ),
    needsTimeOff = !!current?.some((r) => r.timeOff.length);
  const save = async () => {
    if (
      !current ||
      !valid ||
      current.some((r) => r.conflict || r.error) ||
      (needsHours && !ackHours) ||
      (needsTimeOff && !ackTimeOff)
    )
      return;
    markBusy(true);
    setError(null);
    setFailures([]);
    const confirmed = visits
      .filter((v) => v !== null)
      .map((v, index) => ({
        ...v,
        acknowledgeOutsideWorkingHours: ackHours,
        timeOffAcknowledgement:
          ackTimeOff && current[index].timeOff.length
            ? bookingAcknowledgement({ ...base, ...v }, current[index].timeOff)
            : undefined,
      }));
    try {
      const result = await seriesService.save(base, confirmed);
      if (result.failures.length) {
        setFailures(result.failures);
        setPreview(null);
        setAckHours(false);
        setAckTimeOff(false);
        setError(t("clinic.series.nothingSaved"));
      } else {
        onSaved();
      }
    } catch {
      setPreview(null);
      setError(t("clinic.series.saveResultError"));
    } finally {
      markBusy(false);
    }
  };
  const formatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { dateStyle: "full", timeStyle: "short" },
  );
  const endFormatter = new Intl.DateTimeFormat(
    i18n.language === "ar" ? "ar-EG" : "en-GB",
    { timeStyle: "short" },
  );
  return (
    <section className="mt-6 space-y-4 rounded-xl border border-gray-200 p-4 dark:border-gray-700">
      <h3 className="font-semibold text-gray-800 dark:text-white/90">
        {t("clinic.series.title")}
      </h3>
      <p className="text-theme-sm text-gray-500 dark:text-gray-400">
        {t("clinic.series.previewHint")}
      </p>
      <div className="grid gap-4 sm:grid-cols-3">
        <div>
          <Label htmlFor="series-unit">{t("clinic.series.frequency")}</Label>
          <select
            id="series-unit"
            disabled={busy}
            value={rule.unit}
            onChange={(e) => {
              changeRule({
                ...rule,
                unit: e.target.value as Recurrence["unit"],
                interval: 1,
              });
            }}
            className="h-11 w-full rounded-lg border border-gray-300 bg-white px-3 text-theme-sm text-gray-800 dark:border-gray-700 dark:bg-gray-900 dark:text-white/90"
          >
            {["days", "weeks", "months"].map((unit) => (
              <option key={unit} value={unit}>
                {t(`clinic.series.units.${unit}`)}
              </option>
            ))}
          </select>
        </div>
        {rule.unit !== "months" && (
          <div>
            <Label htmlFor="series-interval">{t("clinic.series.every")}</Label>
            <Input
              id="series-interval"
              type="number"
              min={1}
              step={1}
              disabled={busy}
              value={rule.interval}
              onChange={(e) => {
                changeRule({ ...rule, interval: Number(e.target.value) });
              }}
            />
          </div>
        )}
        <div>
          <Label htmlFor="series-count">{t("clinic.series.count")}</Label>
          <Input
            id="series-count"
            type="number"
            min={2}
            max={52}
            step={1}
            value={rule.count}
            disabled={busy}
            onChange={(e) => {
              changeRule({ ...rule, count: Number(e.target.value) });
            }}
          />
        </div>
      </div>
      <Button
        type="button"
        variant="outline"
        disabled={busy}
        onClick={generate}
      >
        {t("clinic.series.generate")}
      </Button>
      {error && (
        <p
          role="alert"
          className="text-theme-sm text-error-600 dark:text-error-400"
        >
          {error}
        </p>
      )}
      {drafts.length > 0 && (
        <>
          <ol className="max-h-120 space-y-3 overflow-auto">
            {drafts.map((d) => {
              const index = active.findIndex((a) => a.key === d.key),
                row = current?.[index],
                failure = failures.find((f) => f.index === index),
                builtRow = built.find((b) => b.key === d.key)!;
              return (
                <li
                  key={d.key}
                  className="rounded-lg border border-gray-200 p-3 dark:border-gray-700"
                >
                  <label className="mb-2 flex items-center gap-2 text-theme-sm text-gray-700 dark:text-gray-200">
                    <input
                      type="checkbox"
                      checked={d.include}
                      disabled={busy}
                      onChange={(e) => {
                        reset();
                        setDrafts(
                          drafts.map((v) =>
                            v.key === d.key
                              ? { ...v, include: e.target.checked }
                              : v,
                          ),
                        );
                      }}
                    />
                    {t("clinic.series.includeVisit", { number: d.key + 1 })}
                  </label>
                  <Input
                    type="datetime-local"
                    value={d.localStart.replace(/:00\.000$/, "")}
                    disabled={busy || !d.include}
                    onChange={(e) => {
                      reset();
                      setDrafts(
                        drafts.map((v) =>
                          v.key === d.key
                            ? { ...v, localStart: e.target.value }
                            : v,
                        ),
                      );
                    }}
                  />
                  {d.include && (
                    <div className="mt-2 space-y-1 text-theme-sm text-gray-600 dark:text-gray-300">
                      {builtRow.visit && (
                        <p>
                          {formatter.format(new Date(builtRow.visit.startsAt))}{" "}
                          —{" "}
                          {endFormatter.format(new Date(builtRow.visit.endsAt))}
                        </p>
                      )}
                      {builtRow.invalid && (
                        <p className="text-error-600 dark:text-error-400">
                          {t("clinic.series.errors.clock")}
                        </p>
                      )}
                      {row && (
                        <>
                          <p
                            className={
                              row.error || row.conflict
                                ? "font-medium text-error-600 dark:text-error-400"
                                : undefined
                            }
                          >
                            {row.error
                              ? t(seriesErrorKey(row.error))
                              : row.conflict
                                ? t("clinic.series.errors.conflict")
                                : t("clinic.series.reviewed")}
                          </p>
                          {row.outsideWorkingHours && (
                            <p>{t("clinic.series.outside")}</p>
                          )}
                          {row.clockChange && (
                            <p>{t("clinic.series.clockChange")}</p>
                          )}
                          {row.timeOff.length > 0 && (
                            <p>{t("clinic.series.timeOff")}</p>
                          )}
                        </>
                      )}
                      {failure && (
                        <p className="text-error-600 dark:text-error-400">
                          {t(seriesErrorKey(failure.code))}
                        </p>
                      )}
                    </div>
                  )}
                </li>
              );
            })}
          </ol>
          {needsHours && (
            <label className="flex items-start gap-3 text-theme-sm text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={ackHours}
                disabled={busy}
                onChange={(e) => setAckHours(e.target.checked)}
                className="mt-1"
              />
              {t("clinic.series.ackHours")}
            </label>
          )}
          {needsTimeOff && (
            <label className="flex items-start gap-3 text-theme-sm text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={ackTimeOff}
                disabled={busy}
                onChange={(e) => setAckTimeOff(e.target.checked)}
                className="mt-1"
              />
              {t("clinic.series.ackTimeOff")}
            </label>
          )}
          <p className="text-theme-sm text-gray-500 dark:text-gray-400">
            {t("clinic.series.selectedCount", { count: active.length })}
          </p>
          <div className="flex flex-wrap gap-3">
            <Button
              type="button"
              variant="outline"
              disabled={busy || !valid}
              onClick={review}
            >
              {t("clinic.series.review")}
            </Button>
            <Button
              type="button"
              disabled={
                busy ||
                !current ||
                !valid ||
                current.some((r) => r.conflict || r.error) ||
                (needsHours && !ackHours) ||
                (needsTimeOff && !ackTimeOff)
              }
              onClick={() => void save()}
            >
              {t(busy ? "clinic.actions.saving" : "clinic.series.confirmSave", {
                count: active.length,
              })}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}
