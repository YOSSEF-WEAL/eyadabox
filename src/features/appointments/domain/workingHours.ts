/**
 * Working-hours evaluation for appointments.
 *
 * The clinic works in the computer's local timezone (see docs/tasks/05). An
 * appointment is "inside working hours" only when every local calendar day it
 * touches is a working day for the practitioner AND the whole overlap with that
 * day falls within that day's configured window.
 *
 * Comparison is done on **local wall-clock fields** (hours/minutes/seconds), not
 * on elapsed milliseconds since midnight. Elapsed-time math is wrong on DST
 * transition days: when the clock jumps forward the local day is shorter than
 * 24 real hours, so a 09:00 appointment would be measured as 08:00. Calendar
 * days are iterated with `new Date(year, month, day)` components for the same
 * reason.
 *
 * This correctly rejects:
 * - appointments on a non-working weekday,
 * - appointments that start before opening or end after closing (seconds are
 *   respected, e.g. 17:00:01 is outside a 17:00 close),
 * - appointments that cross midnight (same-day windows never reach midnight),
 * - appointments that span more than one calendar day.
 */

export interface WorkingInterval {
  day: number;
  isWorking: boolean;
  startsAt: string;
  endsAt: string;
}

export interface WorkingHoursEvaluation {
  inside: boolean;
  /** Local calendar days the appointment touches (1 for a same-day visit). */
  touchedDays: number;
}

const SECONDS_IN_DAY = 24 * 60 * 60;

function secondsFromTime(value: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (
    !Number.isInteger(hours) ||
    !Number.isInteger(minutes) ||
    hours > 23 ||
    minutes > 59
  )
    return null;
  return hours * 3600 + minutes * 60;
}

/** Wall-clock seconds since local midnight; never derived from elapsed time. */
function wallClockSeconds(date: Date): number {
  return (
    date.getHours() * 3600 +
    date.getMinutes() * 60 +
    date.getSeconds() +
    date.getMilliseconds() / 1000
  );
}

export function evaluateAppointmentWorkingHours(
  startsAt: string,
  endsAt: string,
  workingHours: WorkingInterval[],
): WorkingHoursEvaluation {
  const start = new Date(startsAt);
  const end = new Date(endsAt);
  if (
    Number.isNaN(start.getTime()) ||
    Number.isNaN(end.getTime()) ||
    end.getTime() <= start.getTime()
  ) {
    return { inside: false, touchedDays: 0 };
  }

  let touchedDays = 0;
  let day = new Date(start.getFullYear(), start.getMonth(), start.getDate());

  for (;;) {
    const dayStart = new Date(day.getFullYear(), day.getMonth(), day.getDate());
    const dayEnd = new Date(
      day.getFullYear(),
      day.getMonth(),
      day.getDate() + 1,
    );
    if (dayStart.getTime() >= end.getTime()) break;

    touchedDays += 1;

    const segmentStart = start.getTime() > dayStart.getTime() ? start : dayStart;
    const segmentEnd = end.getTime() < dayEnd.getTime() ? end : dayEnd;

    const schedule = workingHours.find((entry) => entry.day === dayStart.getDay());
    if (!schedule || !schedule.isWorking) return { inside: false, touchedDays };

    const opens = secondsFromTime(schedule.startsAt);
    const closes = secondsFromTime(schedule.endsAt);
    if (
      opens === null ||
      closes === null ||
      opens >= closes ||
      opens < 0 ||
      closes > SECONDS_IN_DAY
    ) {
      return { inside: false, touchedDays };
    }

    const segmentStartSeconds = wallClockSeconds(segmentStart);
    const segmentEndSeconds =
      segmentEnd.getTime() >= dayEnd.getTime()
        ? SECONDS_IN_DAY
        : wallClockSeconds(segmentEnd);

    if (segmentStartSeconds < opens || segmentEndSeconds > closes) {
      return { inside: false, touchedDays };
    }

    day = dayEnd;
  }

  return { inside: touchedDays > 0, touchedDays };
}
