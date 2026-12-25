import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import arLocale from "@fullcalendar/react/locales/ar";
import enLocale from "@fullcalendar/react/locales/en-gb";
import {
  todayRange,
  visibleRange,
  dashboardMetrics,
  notificationThrough,
  notificationItems,
} from "./periods.ts";

test("screen day and calendar ranges preserve 23-hour and 25-hour local days", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    for (const [date, hours, from, to] of [
      [
        "2024-03-10T12:00:00",
        23,
        "2024-03-10T05:00:00.000Z",
        "2024-03-11T04:00:00.000Z",
      ],
      [
        "2024-11-03T12:00:00",
        25,
        "2024-11-03T04:00:00.000Z",
        "2024-11-04T05:00:00.000Z",
      ],
    ]) {
      const result = todayRange(new Date(date));
      assert.deepEqual(result, { from, to });
      assert.equal((Date.parse(to) - Date.parse(from)) / 3600000, hours);
      assert.deepEqual(visibleRange(new Date(from), new Date(to)), result);
    }
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("visible year includes padding and rejects reversed or excessive ranges", () => {
  assert.ok(visibleRange(new Date("2023-12-30"), new Date("2025-01-11")));
  assert.throws(() =>
    visibleRange(new Date("2025-01-01"), new Date("2024-01-01")),
  );
  assert.throws(() =>
    visibleRange(new Date("2024-01-01"), new Date("2025-02-01")),
  );
});
test("dashboard metrics preserve cancellation, arrived and completed meanings with native registration count", () => {
  const statuses = [
    "scheduled",
    "confirmed",
    "arrived",
    "completed",
    "cancelled",
    "no_show",
  ];
  assert.deepEqual(
    dashboardMetrics(
      statuses.map((status) => ({ status })),
      151,
    ),
    {
      todayAppointments: 5,
      waitingPatients: 1,
      completedVisits: 1,
      newPatients: 151,
    },
  );
});
test("notification rules retain old overdue, today precedence and inclusive 24-hour horizon", () => {
  const now = new Date(2024, 5, 1, 12);
  const tomorrow = new Date(2024, 5, 2, 0);
  const end = new Date(now.getTime() + 86400000);
  const row = (id, startsAt, status = "scheduled") => ({
    id,
    startsAt: new Date(startsAt).toISOString(),
    status,
    patientName: `Patient ${id}`,
  });
  const items = notificationItems(
    [
      row("old", "2001-01-01"),
      row("now", now),
      row("midnight", tomorrow, "confirmed"),
      row("end", end),
      row("beyond", end.getTime() + 1),
      ...["arrived", "completed", "no_show", "cancelled"].map((status) =>
        row(status, now, status),
      ),
    ],
    now,
  );
  assert.deepEqual(
    items.map((n) => [n.id, n.kind]),
    [
      ["overdue:old", "overdue"],
      ["today:now", "today"],
      ["upcoming:midnight", "upcoming"],
      ["upcoming:end", "upcoming"],
    ],
  );
  assert.equal(notificationThrough(now), end.toISOString());
  assert.equal(items[0].patientName, "Patient old");
});
test("notification upper bound includes all of a 25-hour fall day even before 24-hour horizon", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    const now = new Date("2024-11-03T00:00:00");
    assert.equal(notificationThrough(now), "2024-11-04T04:59:59.999Z");
    const rows = notificationItems(
      [
        {
          id: "last",
          startsAt: notificationThrough(now),
          status: "scheduled",
          patientName: "Last",
        },
      ],
      now,
    );
    assert.equal(rows[0].kind, "today");
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("calendar uses bundled locales, Saturday, inherited RTL and translated view labels", () => {
  assert.equal(arLocale.direction, "rtl");
  assert.equal(arLocale.moreLinkText, "أخرى");
  assert.equal(enLocale.code, "en-gb");
  assert.match(
    new Intl.DateTimeFormat("ar", { month: "long" }).format(
      new Date(2024, 0, 1),
    ),
    /يناير/,
  );
  assert.match(
    new Intl.DateTimeFormat("ar", { weekday: "long" }).format(
      new Date(2024, 0, 6),
    ),
    /السبت/,
  );
  const calendar = readFileSync(
    new URL(
      "../../../components/appointments/ClinicAppointmentsCalendar.tsx",
      import.meta.url,
    ),
    "utf8",
  );
  assert.match(calendar, /firstDay=\{WEEK_START\}/);
  assert.match(calendar, /locale=\{i18n.language/);
  assert.doesNotMatch(calendar, /key=\{dir\}/);
  const event = readFileSync(
    new URL(
      "../../../components/calendar/CalendarEventItem.tsx",
      import.meta.url,
    ),
    "utf8",
  );
  assert.doesNotMatch(event, /dir="ltr"/);
});
