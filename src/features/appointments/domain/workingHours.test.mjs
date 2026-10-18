import test from "node:test";
import assert from "node:assert/strict";
import { evaluateAppointmentWorkingHours } from "./workingHours.ts";

const ALL_DAYS = [0, 1, 2, 3, 4, 5, 6];

function intervals(workingDays, startsAt = "09:00", endsAt = "17:00") {
  return ALL_DAYS.map((day) => ({ day, isWorking: workingDays.includes(day), startsAt, endsAt }));
}

function dateForWeekday(weekday, hour, minute = 0, second = 0) {
  const date = new Date(2026, 0, 1, hour, minute, second, 0);
  while (date.getDay() !== weekday) date.setDate(date.getDate() + 1);
  return date;
}

function localDateTime(year, month, day, hour, minute = 0) {
  return new Date(year, month, day, hour, minute, 0, 0);
}

function iso(date) {
  return date.toISOString();
}

test("inside normal working hours", () => {
  const start = dateForWeekday(1, 10, 0);
  const end = dateForWeekday(1, 10, 30);
  assert.deepEqual(evaluateAppointmentWorkingHours(iso(start), iso(end), intervals(ALL_DAYS)), { inside: true, touchedDays: 1 });
});

test("exact opening and closing boundaries are inside", () => {
  const start = dateForWeekday(2, 9, 0);
  const end = dateForWeekday(2, 17, 0);
  assert.equal(evaluateAppointmentWorkingHours(iso(start), iso(end), intervals(ALL_DAYS)).inside, true);
});

test("before opening and after closing are outside", () => {
  assert.equal(evaluateAppointmentWorkingHours(iso(dateForWeekday(3, 8, 30)), iso(dateForWeekday(3, 9, 10)), intervals(ALL_DAYS)).inside, false);
  assert.equal(evaluateAppointmentWorkingHours(iso(dateForWeekday(3, 16, 50)), iso(dateForWeekday(3, 17, 10)), intervals(ALL_DAYS)).inside, false);
});

test("non-working weekday is outside", () => {
  const weekday = 1;
  const others = ALL_DAYS.filter((day) => day !== weekday);
  assert.equal(evaluateAppointmentWorkingHours(iso(dateForWeekday(weekday, 10)), iso(dateForWeekday(weekday, 10, 30)), intervals(others)).inside, false);
});

test("crossing midnight is outside even when both weekdays work", () => {
  const monday = dateForWeekday(1, 23, 0);
  const tuesday = new Date(monday.getTime() + 2 * 60 * 60 * 1000);
  assert.equal(evaluateAppointmentWorkingHours(iso(monday), iso(tuesday), intervals([1, 2])).inside, false);
});

test("multi-day appointments are outside", () => {
  const start = dateForWeekday(1, 10, 0);
  const end = new Date(start.getTime() + 48 * 60 * 60 * 1000);
  assert.equal(evaluateAppointmentWorkingHours(iso(start), iso(end), intervals(ALL_DAYS)).inside, false);
});

test("a late appointment that stays within the same day is inside", () => {
  const start = dateForWeekday(1, 22, 30);
  const end = dateForWeekday(1, 23, 0);
  const lateShift = ALL_DAYS.map((day) => ({ day, isWorking: true, startsAt: "00:00", endsAt: "23:59" }));
  assert.equal(evaluateAppointmentWorkingHours(iso(start), iso(end), lateShift).inside, true);
});

test("invalid ranges and empty schedules are outside", () => {
  const start = dateForWeekday(1, 10, 0);
  const end = new Date(start.getTime() - 60_000);
  assert.equal(evaluateAppointmentWorkingHours(iso(start), iso(end), intervals(ALL_DAYS)).inside, false);
  assert.equal(evaluateAppointmentWorkingHours(iso(start), iso(new Date(start.getTime() + 30 * 60_000)), []).inside, false);
});

test("seconds are respected at the closing boundary", () => {
  const day = 3;
  const atClose = evaluateAppointmentWorkingHours(
    iso(dateForWeekday(day, 16, 30, 0)),
    iso(dateForWeekday(day, 17, 0, 0)),
    intervals(ALL_DAYS),
  );
  assert.equal(atClose.inside, true);

  const oneSecondLate = evaluateAppointmentWorkingHours(
    iso(dateForWeekday(day, 16, 30, 0)),
    iso(dateForWeekday(day, 17, 0, 1)),
    intervals(ALL_DAYS),
  );
  assert.equal(oneSecondLate.inside, false);
});

// Regression for DST: on Africa/Cairo 2026-04-24 the clock jumps forward at
// midnight, so the local day is shorter than 24 real hours. Elapsed-time math
// measured 09:00 as 08:00 and wrongly reported "outside". This must pass under
// both `TZ=Africa/Cairo` and `TZ=UTC`.
test("uses wall-clock fields across the Africa/Cairo spring-forward day", () => {
  const weekday = new Date(2026, 3, 24).getDay();
  const schedule = ALL_DAYS.map((day) => ({ day, isWorking: day === weekday, startsAt: "09:00", endsAt: "17:00" }));
  const start = iso(localDateTime(2026, 3, 24, 9, 0));
  const end = iso(localDateTime(2026, 3, 24, 9, 30));
  assert.equal(evaluateAppointmentWorkingHours(start, end, schedule).inside, true);

  const justAfterClose = iso(localDateTime(2026, 3, 24, 17, 30));
  assert.equal(evaluateAppointmentWorkingHours(start, justAfterClose, schedule).inside, false);
});
