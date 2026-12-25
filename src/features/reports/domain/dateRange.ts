import type { LocalDay, RangePreset } from "./types";

export const WEEK_START = 6; // Shared by the calendar and reports.
export function localDate(date = new Date()): string {
  return `${String(date.getFullYear()).padStart(4, "0")}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}
function parse(value: string): Date {
  const date = new Date(`${value}T12:00:00`);
  if (
    !/^\d{4}-\d{2}-\d{2}$/.test(value) ||
    !Number.isFinite(date.getTime()) ||
    date.getFullYear() < 1 ||
    localDate(date) !== value
  )
    throw new Error("DATA_INVALID");
  return date;
}
export function isLocalDate(value: string): boolean {
  try {
    parse(value);
    return true;
  } catch {
    return false;
  }
}
function next(value: string): string {
  const date = parse(value);
  date.setDate(date.getDate() + 1);
  return localDate(date);
}

/** UI dates are inclusive. Instants are local midnights, with an exclusive final end. */
export function buildLocalDays(from: string, through: string): LocalDay[] {
  parse(from);
  parse(through);
  if (from > through) throw new Error("DATA_INVALID");
  const days: LocalDay[] = [];
  for (let date = from; date <= through; date = next(date)) {
    if (days.length === 366) throw new Error("DATA_INVALID");
    days.push({
      date,
      from: new Date(`${date}T00:00:00`).toISOString(),
      to: new Date(`${next(date)}T00:00:00`).toISOString(),
    });
  }
  return days;
}

export function presetRange(
  preset: Exclude<RangePreset, "custom">,
  now = new Date(),
): { from: string; through: string } {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12);
  const end = new Date(start);
  if (preset === "week") {
    start.setDate(start.getDate() - ((start.getDay() - WEEK_START + 7) % 7));
    end.setTime(start.getTime());
    end.setDate(end.getDate() + 6);
  } else if (preset === "month") {
    start.setDate(1);
    end.setMonth(end.getMonth() + 1, 0);
  }
  return { from: localDate(start), through: localDate(end) };
}
