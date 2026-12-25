import test from "node:test";
import assert from "node:assert/strict";
import { buildLocalDays, isLocalDate, presetRange } from "./dateRange.ts";

test("today, Saturday week start, month and inclusive custom ranges", () => {
  const now = new Date(2026, 11, 25, 15);
  assert.deepEqual(presetRange("today", now), {
    from: "2026-12-25",
    through: "2026-12-25",
  });
  assert.deepEqual(presetRange("week", now), {
    from: "2026-12-19",
    through: "2026-12-25",
  });
  assert.deepEqual(presetRange("week", new Date(2026, 11, 26, 15)), {
    from: "2026-12-26",
    through: "2027-01-01",
  });
  assert.deepEqual(presetRange("month", new Date(2024, 1, 29, 12)), {
    from: "2024-02-01",
    through: "2024-02-29",
  });
  const days = buildLocalDays("2024-02-28", "2024-03-01");
  assert.equal(days.length, 3);
  assert.equal(days[0].to, days[1].from);
  assert.equal(days[1].to, days[2].from);
});
test("rejects invalid dates, reversed ranges and more than 366 days", () => {
  for (const [from, to] of [
    ["2025-02-29", "2025-03-01"],
    ["", "2026-01-01"],
    ["2026-02-01", "2026-01-01"],
    ["2024-01-01", "2025-01-01"],
  ])
    assert.throws(() => buildLocalDays(from, to));
  assert.equal(buildLocalDays("2024-01-01", "2024-12-31").length, 366);
});
test("only real calendar dates are accepted from a link", () => {
  assert.equal(isLocalDate("2024-02-29"), true);
  for (const value of ["2026-02-29", "2026-6-8", "today", ""])
    assert.equal(isLocalDate(value), false);
});
test("local day boundaries honor 23-hour and 25-hour DST days, not UTC dates", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    const [spring] = buildLocalDays("2024-03-10", "2024-03-10");
    assert.equal(spring.from, "2024-03-10T05:00:00.000Z");
    assert.equal(spring.to, "2024-03-11T04:00:00.000Z");
    assert.equal(
      (Date.parse(spring.to) - Date.parse(spring.from)) / 3600000,
      23,
    );
    const [fall] = buildLocalDays("2024-11-03", "2024-11-03");
    assert.equal((Date.parse(fall.to) - Date.parse(fall.from)) / 3600000, 25);
    const days = buildLocalDays("2024-11-02", "2024-11-04");
    assert.equal(days[0].to, days[1].from);
    assert.equal(days[1].to, days[2].from);
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("midnight DST transitions are constructed separately for each date", () => {
  const previous = process.env.TZ;
  process.env.TZ = "Africa/Cairo";
  try {
    const days = buildLocalDays("2024-04-25", "2024-04-28");
    assert.equal(days[0].to, days[1].from);
    assert.equal(days[1].to, days[2].from);
    assert.equal(new Date(days[2].from).getHours(), 0);
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
