import test from "node:test";
import assert from "node:assert/strict";
import { AppointmentService } from "../../appointments/services/appointmentService.ts";
import { bookingAcknowledgement } from "../domain/dates.ts";
const input = {
  patientId: "patient",
  practitionerId: "p",
  startsAt: "2026-07-10T10:00:00.000Z",
  endsAt: "2026-07-10T10:30:00.000Z",
  status: "scheduled",
};
function setup() {
  let periods = [{ id: "off", revision: 1 }],
    existing = null;
  const calls = [];
  const repo = {
    async create(value, ack) {
      calls.push([value, ack]);
      return { id: "saved", ...value };
    },
    async update(id, value, ack) {
      calls.push([value, ack]);
      return { id, ...value };
    },
    async findById() {
      return existing;
    },
  };
  const service = new AppointmentService(
    repo,
    {
      async findById() {
        return { archivedAt: null };
      },
    },
    {
      async findById() {
        return null;
      },
    },
    {
      async checkAppointment() {
        return periods;
      },
    },
  );
  return {
    service,
    calls,
    periods,
    setPeriods: (value) => (periods = value),
    setExisting: (value) => (existing = value),
  };
}
test("booking service refuses unconfirmed time off and forwards only a matching explicit confirmation", async () => {
  const { service, calls, periods } = setup();
  await assert.rejects(() => service.create(input), /APPOINTMENT_TIME_OFF/);
  assert.equal(calls.length, 0);
  const ack = bookingAcknowledgement(input, periods);
  await service.create(input, { timeOffAcknowledgement: ack });
  assert.deepEqual(calls[0], [{...input,reason:undefined,notes:undefined}, ack]);
  await assert.rejects(
    () =>
      service.create(
        { ...input, practitionerId: "other" },
        { timeOffAcknowledgement: ack },
      ),
    /APPOINTMENT_TIME_OFF/,
  );
  assert.equal(calls.length, 1);
});
test("changing time off after a review refuses saving without any write", async () => {
  const f = setup(),
    ack = bookingAcknowledgement(input, f.periods);
  f.setPeriods([{ id: "off", revision: 2 }]);
  await assert.rejects(
    () => f.service.create(input, { timeOffAcknowledgement: ack }),
    /APPOINTMENT_TIME_OFF/,
  );
  assert.equal(f.calls.length, 0);
});
test("editing only notes or completing an unchanged booking needs no new time-off confirmation, but moving does", async () => {
  const f = setup();
  f.setExisting({ ...input });
  await f.service.update("id", { ...input, notes: "Updated" });
  await f.service.update("id", { ...input, status: "completed" });
  await assert.rejects(
    () =>
      f.service.update("id", {
        ...input,
        startsAt: "2026-07-10T09:00:00.000Z",
      }),
    /APPOINTMENT_TIME_OFF/,
  );
  assert.equal(f.calls.length, 2);
  await f.service.create({ ...input, status: "cancelled" });
  assert.equal(f.calls.length, 3);
});
