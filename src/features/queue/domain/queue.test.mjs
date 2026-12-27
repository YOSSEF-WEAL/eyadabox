import test from "node:test";
import assert from "node:assert/strict";
import { queueGroups, elapsedMinutes, queueAction } from "./queue.ts";
import { QueueService } from "../services/queueService.ts";
test("waiting, called-in and expected groups preserve loaded ordering and unknown arrival times", () => {
  const rows = [
    {
      appointmentId: "first",
      status: "arrived",
      calledAt: null,
      arrivedAt: null,
      startsAt: "2026-01-01T10:30:00.000Z",
    },
    {
      appointmentId: "second",
      status: "arrived",
      calledAt: "2026-01-01T10:00:00.000Z",
      arrivedAt: "2026-01-01T09:50:00.000Z",
    },
    { appointmentId: "third", status: "confirmed" },
  ];
  const groups = queueGroups(rows, new Date("2026-01-01T11:00:00.000Z"));
  assert.deepEqual(groups.waiting, [rows[0]]);
  assert.deepEqual(groups.room, [rows[1]]);
  assert.deepEqual(groups.expected, [rows[2]]);
  assert.equal(elapsedMinutes(null), null);
  assert.equal(
    elapsedMinutes(
      "2026-01-01T10:00:00.000Z",
      new Date("2026-01-01T10:14:59.000Z"),
    ),
    14,
  );
});
test("queue actions carry appointment and neighbor concurrency checks from the loaded rows", () => {
  const row = {
      appointmentId: "first",
      status: "arrived",
      updatedAt: "stamp",
      revision: 3,
    },
    neighbor = { appointmentId: "second", revision: 5 };
  assert.deepEqual(queueAction(row, "down", "p", neighbor), {
    appointmentId: "first",
    expectedStatus: "arrived",
    expectedUpdatedAt: "stamp",
    expectedRevision: 3,
    action: "down",
    practitionerId: "p",
    neighbor: { appointmentId: "second", revision: 5 },
  });
});
test("today queue uses local calendar boundaries on 23-hour and 25-hour days", async () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    const calls = [];
    const service = new QueueService({
      async load(...args) {
        calls.push(args);
        return [];
      },
    });
    await service.today(null, new Date("2024-03-10T12:00:00"));
    await service.today("p", new Date("2024-11-03T12:00:00"));
    assert.deepEqual(calls, [
      ["2024-03-10T05:00:00.000Z", "2024-03-11T04:00:00.000Z", null],
      ["2024-11-03T04:00:00.000Z", "2024-11-04T05:00:00.000Z", "p"],
    ]);
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("visits left open on earlier days leave the live queue, but a clinic working past midnight keeps its patients", () => {
  const at = (day, hour) => new Date(2026, 0, day, hour).toISOString();
  const row = (appointmentId, arrivedAt, startsAt = at(5, 9)) => ({
    appointmentId,
    status: "arrived",
    calledAt: null,
    arrivedAt,
    startsAt,
  });
  const rows = [
    row("legacy", null, at(1, 10)),
    row("tonight", at(5, 22)),
    row("early", at(6, 8), at(9, 9)),
  ];
  const ids = (list) => list.map((r) => r.appointmentId);
  const afterMidnight = queueGroups(rows.slice(0, 2), new Date(2026, 0, 6, 1));
  assert.deepEqual(ids(afterMidnight.waiting), ["tonight"]);
  assert.deepEqual(ids(afterMidnight.leftOpen), ["legacy"]);
  const morning = queueGroups(rows, new Date(2026, 0, 6, 9));
  assert.deepEqual(ids(morning.waiting), ["early"]);
  assert.deepEqual(ids(morning.leftOpen), ["legacy", "tonight"]);
});
