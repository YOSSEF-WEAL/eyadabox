import { isLocalDate, localDate } from "../../reports/domain/dateRange.ts";
import type { Recurrence, DraftVisit, SeriesVisit } from "./types";
export function localSeriesTime(instant: string): string {
  const d = new Date(instant);
  return new Date(d.getTime() - d.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 23);
}
export function seriesInstant(local: string, original?: string): string {
  if (original && localSeriesTime(original).slice(0, local.length) === local)
    return original;
  const d = new Date(local),
    expanded =
      local.length === 16
        ? `${local}:00.000`
        : local.length === 19
          ? `${local}.000`
          : local.padEnd(23, "0");
  if (
    !isLocalDate(local.slice(0, 10)) ||
    !Number.isFinite(d.getTime()) ||
    localSeriesTime(d.toISOString()) !== expanded
  )
    throw new Error("SERIES_LOCAL_TIME_INVALID");
  return d.toISOString();
}
export function generateVisits(
  startsAt: string,
  rule: Recurrence,
): DraftVisit[] {
  if (
    !Number.isInteger(rule.count) ||
    rule.count < 2 ||
    rule.count > 52 ||
    !Number.isSafeInteger(rule.interval) ||
    rule.interval < 1 ||
    !["days", "weeks", "months"].includes(rule.unit) ||
    (rule.unit === "months" && rule.interval !== 1)
  )
    throw new Error("SERIES_RULE_INVALID");
  const start = new Date(startsAt),
    time = localSeriesTime(startsAt).slice(10),
    date = localDate(start);
  return Array.from({ length: rule.count }, (_, key) => {
    const day = new Date(`${date.slice(0, 7)}-01T12:00:00.000Z`);
    if (rule.unit === "months") {
      day.setUTCMonth(day.getUTCMonth() + key);
      const last = new Date(day);
      last.setUTCMonth(last.getUTCMonth() + 1, 0);
      day.setUTCDate(Math.min(start.getDate(), last.getUTCDate()));
    } else {
      day.setUTCDate(
        start.getDate() + key * rule.interval * (rule.unit === "weeks" ? 7 : 1),
      );
    }
    if (
      !Number.isFinite(day.getTime()) ||
      day.getUTCFullYear() < 1 ||
      day.getUTCFullYear() > 9999
    )
      throw new Error("SERIES_RULE_INVALID");
    return {
      key,
      localStart: day.toISOString().slice(0, 10) + time,
      include: true,
    };
  });
}
export function toSeriesVisit(
  draft: DraftVisit,
  durationMs: number,
  original?: string,
): SeriesVisit {
  if (!Number.isFinite(durationMs) || durationMs <= 0)
    throw new Error("SERIES_RULE_INVALID");
  const startsAt = seriesInstant(draft.localStart, original);
  return {
    startsAt,
    endsAt: new Date(Date.parse(startsAt) + durationMs).toISOString(),
  };
}
