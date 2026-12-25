import { buildLocalDays, localDate } from "../../reports/domain/dateRange.ts";
import type { AppointmentRange, AppointmentRow } from "./types";

export function todayRange(now = new Date()): AppointmentRange {
  const [day] = buildLocalDays(localDate(now), localDate(now));
  return { from: day.from, to: day.to };
}
/** FullCalendar supplies exclusive local-calendar boundaries, including padding. */
export function visibleRange(start: Date, end: Date): AppointmentRange {
  const from = start.toISOString(),
    to = end.toISOString();
  if (from >= to || end.getTime() - start.getTime() > 380 * 86_400_000)
    throw new Error("DATA_INVALID");
  return { from, to };
}
export function dashboardMetrics(
  today: AppointmentRow[],
  registeredPatients: number,
) {
  const visits = today.filter((a) => a.status !== "cancelled");
  return {
    todayAppointments: visits.length,
    waitingPatients: visits.filter((a) => a.status === "arrived").length,
    completedVisits: visits.filter((a) => a.status === "completed").length,
    newPatients: registeredPatients,
  };
}
export function notificationThrough(now: Date): string {
  const tomorrow = new Date(todayRange(now).to).getTime();
  // Today's end is exclusive; the next 24 hours includes the exact final instant.
  return new Date(
    Math.max(tomorrow - 1, now.getTime() + 86_400_000),
  ).toISOString();
}
export function notificationItems(appointments: AppointmentRow[], now: Date) {
  const tomorrow = new Date(todayRange(now).to);
  const nextDay = now.getTime() + 86_400_000;
  return appointments
    .flatMap((a) => {
      if (a.status !== "scheduled" && a.status !== "confirmed") return [];
      const startsAt = new Date(a.startsAt);
      const kind: "overdue" | "today" | "upcoming" | null =
        startsAt < now
          ? "overdue"
          : startsAt < tomorrow
            ? "today"
            : startsAt.getTime() <= nextDay
              ? "upcoming"
              : null;
      return kind
        ? [
            {
              id: `${kind}:${a.id}`,
              kind,
              patientName: a.patientName,
              startsAt,
            },
          ]
        : [];
    })
    .sort((a, b) => a.startsAt.getTime() - b.startsAt.getTime());
}
