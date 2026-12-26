import { isLocalDate, localDate } from "../../reports/domain/dateRange.ts";
import type {
  Appointment,
  SaveAppointmentInput,
} from "../../appointments/domain/types";
import type { BookingAcknowledgement, PeriodInput, TimeOff } from "./types";

export function validatePeriod(input: PeriodInput): PeriodInput {
  for (const value of [input.firstDate, input.lastDate]) {
    if (!isLocalDate(value)) throw new Error("DATA_INVALID");
  }
  if (
    !input.practitionerId.trim() ||
    input.practitionerId.length > 200 ||
    input.firstDate > input.lastDate ||
    input.lastDate === "9999-12-31" ||
    (input.reason?.trim().length ?? 0) > 1000
  )
    throw new Error("DATA_INVALID");
  return { ...input, reason: input.reason?.trim() || undefined };
}
export function exclusiveDate(lastDate: string): string {
  const date = new Date(`${lastDate}T12:00:00`);
  date.setDate(date.getDate() + 1);
  return localDate(date);
}
export function touchesPeriod(
  start: string,
  end: string,
  firstDate: string,
  lastDate: string,
): boolean {
  return (
    localDate(new Date(start)) <= lastDate &&
    localDate(new Date(Date.parse(end) - 1)) >= firstDate
  );
}
export function needsTimeOffConfirmation(
  input: SaveAppointmentInput,
  existing?: Appointment | null,
): boolean {
  return (
    input.status !== "cancelled" &&
    (!existing ||
      existing.status === "cancelled" ||
      existing.practitionerId !== input.practitionerId ||
      existing.startsAt !== input.startsAt ||
      existing.endsAt !== input.endsAt)
  );
}
export function bookingAcknowledgement(
  input: Pick<SaveAppointmentInput, "practitionerId" | "startsAt" | "endsAt">,
  periods: TimeOff[],
): BookingAcknowledgement {
  return {
    practitionerId: input.practitionerId,
    startsAt: input.startsAt,
    endsAt: input.endsAt,
    periods: periods
      .map((p) => ({ id: p.id, revision: p.revision }))
      .sort((a, b) => a.id.localeCompare(b.id)),
  };
}
export function matchesAcknowledgement(
  input: SaveAppointmentInput,
  periods: TimeOff[],
  ack?: BookingAcknowledgement,
): boolean {
  if (!periods.length) return true;
  return (
    !!ack &&
    JSON.stringify(bookingAcknowledgement(input, periods)) ===
      JSON.stringify(ack)
  );
}
