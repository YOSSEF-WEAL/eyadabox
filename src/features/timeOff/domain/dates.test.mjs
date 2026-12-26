import test from "node:test";
import assert from "node:assert/strict";
import {
  validatePeriod,
  exclusiveDate,
  touchesPeriod,
  bookingAcknowledgement,
  matchesAcknowledgement,
  needsTimeOffConfirmation,
} from "./dates.ts";
const period = {
  id: "off",
  revision: 1,
  firstDate: "2024-03-10",
  lastDate: "2024-03-11",
  practitionerId: "p",
};
const input = {
  patientId: "patient",
  practitionerId: "p",
  startsAt: "2024-03-10T15:00:00.000Z",
  endsAt: "2024-03-10T15:30:00.000Z",
  status: "scheduled",
};
test("time-off dates are real inclusive local dates and reasons are bounded", () => {
  assert.deepEqual(
    validatePeriod({
      practitionerId: "p",
      firstDate: "2024-02-29",
      lastDate: "2024-02-29",
      reason: "  Review  ",
    }),
    {
      practitionerId: "p",
      firstDate: "2024-02-29",
      lastDate: "2024-02-29",
      reason: "Review",
    },
  );
  for (const [firstDate, lastDate] of [
    ["2025-02-29", "2025-03-01"],
    ["2024-03-11", "2024-03-10"],
    ["", "2024-03-10"],
    ["0000-01-01", "0000-01-01"],
    ["9999-12-31", "9999-12-31"],
  ])
    assert.throws(() =>
      validatePeriod({ practitionerId: "p", firstDate, lastDate }),
    );
  assert.throws(() =>
    validatePeriod({
      practitionerId: "p",
      firstDate: "2024-01-01",
      lastDate: "2024-01-01",
      reason: "a".repeat(1001),
    }),
  );
});
test("calendar time off has an exclusive day after the inclusive last date across DST and year ends", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    assert.equal(exclusiveDate("2024-03-10"), "2024-03-11");
    assert.equal(exclusiveDate("2024-11-03"), "2024-11-04");
    assert.equal(exclusiveDate("2024-12-31"), "2025-01-01");
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("appointments touching either edge need review while exclusive midnight does not", () => {
  const previous = process.env.TZ;
  process.env.TZ = "America/New_York";
  try {
    assert.equal(
      touchesPeriod(
        "2024-03-10T05:00:00.000Z",
        "2024-03-10T05:30:00.000Z",
        "2024-03-10",
        "2024-03-10",
      ),
      true,
    );
    assert.equal(
      touchesPeriod(
        "2024-03-11T03:30:00.000Z",
        "2024-03-11T04:00:00.000Z",
        "2024-03-10",
        "2024-03-10",
      ),
      true,
    );
    assert.equal(
      touchesPeriod(
        "2024-03-10T04:30:00.000Z",
        "2024-03-10T05:00:00.000Z",
        "2024-03-10",
        "2024-03-10",
      ),
      false,
    );
    assert.equal(
      touchesPeriod(
        "2024-03-11T04:00:00.000Z",
        "2024-03-11T04:30:00.000Z",
        "2024-03-10",
        "2024-03-10",
      ),
      false,
    );
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
});
test("confirmation is invalid after practitioner, start, end or time-off revision changes", () => {
  const ack = bookingAcknowledgement(input, [period]);
  assert.equal(matchesAcknowledgement(input, [period], ack), true);
  for (const change of [
    { practitionerId: "other" },
    { startsAt: "2024-03-10T15:15:00.000Z" },
    { endsAt: "2024-03-10T16:00:00.000Z" },
  ])
    assert.equal(
      matchesAcknowledgement({ ...input, ...change }, [period], ack),
      false,
    );
  assert.equal(
    matchesAcknowledgement(input, [{ ...period, revision: 2 }], ack),
    false,
  );
  assert.equal(matchesAcknowledgement(input, [period]), false);
});
test("unchanged bookings and cancellations are exempt; moving and reinstating a cancelled booking need confirmation", () => {
  assert.equal(needsTimeOffConfirmation(input, { ...input }), false);
  assert.equal(
    needsTimeOffConfirmation({ ...input, status: "completed" }, { ...input }),
    false,
  );
  assert.equal(
    needsTimeOffConfirmation({ ...input, status: "cancelled" }),
    false,
  );
  assert.equal(
    needsTimeOffConfirmation(input, { ...input, status: "cancelled" }),
    true,
  );
  assert.equal(
    needsTimeOffConfirmation(
      { ...input, practitionerId: "other" },
      { ...input },
    ),
    true,
  );
});
