import test from "node:test";
import assert from "node:assert/strict";
import {
  generateVisits,
  localSeriesTime,
  seriesInstant,
  toSeriesVisit,
} from "./dates.ts";
import { SeriesService } from "../services/seriesService.ts";
function zone(name, fn) {
  const old = process.env.TZ;
  process.env.TZ = name;
  try {
    fn();
  } finally {
    if (old === undefined) delete process.env.TZ;
    else process.env.TZ = old;
  }
}
test("day and week series retain wall-clock time and duration across both DST changes", () =>
  zone("America/New_York", () => {
    for (const [start, unit, interval] of [
      ["2024-03-09T14:15:17.123Z", "days", 1],
      ["2024-10-27T13:15:17.123Z", "weeks", 1],
    ]) {
      const drafts = generateVisits(start, { unit, interval, count: 3 });
      const visits = drafts.map((d) =>
        toSeriesVisit(d, 45 * 60000, d.key === 0 ? start : undefined),
      );
      assert.ok(drafts.every((d) => d.localStart.endsWith("T09:15:17.123")));
      assert.ok(
        visits.every(
          (v) => Date.parse(v.endsAt) - Date.parse(v.startsAt) === 45 * 60000,
        ),
      );
      assert.notEqual(
        new Date(visits[0].startsAt).getTimezoneOffset(),
        new Date(visits[2].startsAt).getTimezoneOffset(),
      );
    }
  }));
test("monthly dates clamp to each month's last day without drifting from the original day", () =>
  zone("UTC", () => {
    for (const [start, expected] of [
      ["2024-01-31T10:00:00.000Z", ["2024-01-31", "2024-02-29", "2024-03-31"]],
      ["2025-12-31T10:00:00.000Z", ["2025-12-31", "2026-01-31", "2026-02-28"]],
    ])
      assert.deepEqual(
        generateVisits(start, { unit: "months", interval: 1, count: 3 }).map(
          (d) => d.localStart.slice(0, 10),
        ),
        expected,
      );
  }));
test("nonexistent local times require editing or skipping; untouched repeated-hour instants preserve milliseconds", () =>
  zone("America/New_York", () => {
    const drafts = generateVisits("2024-03-09T07:30:00.000Z", {
      unit: "days",
      interval: 1,
      count: 3,
    });
    assert.equal(drafts[1].localStart, "2024-03-10T02:30:00.000");
    assert.throws(
      () => toSeriesVisit(drafts[1], 1800000),
      /SERIES_LOCAL_TIME_INVALID/,
    );
    drafts[1].include = false;
    assert.equal(
      drafts.filter((d) => d.include).map((d) => toSeriesVisit(d, 1800000))
        .length,
      2,
    );
    const original = "2024-11-03T06:30:15.123Z";
    assert.equal(seriesInstant(localSeriesTime(original), original), original);
  }));
test("calendar generation preserves a skipped civil date for explicit review and validates bounded recurrence", () => {
  zone("Pacific/Apia", () => {
    const drafts = generateVisits("2011-12-29T19:00:00.000Z", {
      unit: "days",
      interval: 1,
      count: 3,
    });
    assert.deepEqual(
      drafts.map((d) => d.localStart.slice(0, 10)),
      ["2011-12-29", "2011-12-30", "2011-12-31"],
    );
    assert.throws(
      () => toSeriesVisit(drafts[1], 1800000),
      /SERIES_LOCAL_TIME_INVALID/,
    );
  });
  for (const rule of [
    { unit: "days", interval: 1, count: 1 },
    { unit: "days", interval: 1, count: 53 },
    { unit: "days", interval: 0, count: 2 },
    { unit: "months", interval: 2, count: 2 },
  ])
    assert.throws(
      () => generateVisits("2026-01-01T10:00:00.000Z", rule),
      /SERIES_RULE_INVALID/,
    );
  assert.equal(
    generateVisits("2026-01-01T10:00:00.000Z", {
      unit: "days",
      interval: 400,
      count: 52,
    }).length,
    52,
  );
});
test("preview and explicit save are separate repository calls and omit unrecognized base properties", async () => {
  const calls = [];
  const repository = {
    preview: async (base, visits) => {
      calls.push(["preview", base, visits]);
      return [];
    },
    save: async (base, visits) => {
      calls.push(["save", base, visits]);
      return { seriesId: "group", appointmentIds: [], failures: [] };
    },
  };
  const service = new SeriesService(repository);
  const base = {
    patientId: "patient",
    practitionerId: "practitioner",
    startsAt: "2026-07-10T10:00:00.000Z",
    endsAt: "2026-07-10T10:30:00.000Z",
    status: "scheduled",
    reason: null,
    notes: null,
    seriesId: "forged",
    medical: "SECRET",
  };
  const visits = [{ startsAt: base.startsAt, endsAt: base.endsAt }];
  await service.preview(base, visits);
  assert.equal(calls.length, 1);
  assert.equal(calls[0][0], "preview");
  assert.equal("medical" in calls[0][1], false);
  assert.equal("seriesId" in calls[0][1], false);
  await service.save(base, visits);
  assert.equal(calls[1][0], "save");
});
