import test from "node:test";
import assert from "node:assert/strict";
import { AppointmentService, OUTSIDE_WORKING_HOURS_CODE } from "../services/appointmentService.ts";

const ALL_DAYS = [0, 1, 2, 3, 4, 5, 6];
const workingHours = ALL_DAYS.map((day) => ({ day, isWorking: true, startsAt: "09:00", endsAt: "17:00" }));

function at(hour, minute = 0) {
  const date = new Date(2026, 5, 1, hour, minute, 0, 0);
  return date.toISOString();
}

const insideInput = { patientId: "PT-1", practitionerId: "DR-1", startsAt: at(10), endsAt: at(10, 30), status: "scheduled" };
const outsideInput = { patientId: "PT-1", practitionerId: "DR-1", startsAt: at(7), endsAt: at(8), status: "scheduled" };

function makeService({ archived = false, conflict = false, practitioner = true } = {}) {
  const calls = { create: [], update: [] };
  const repository = {
    async findById() { return null; },
    async search() { return []; },
    async listByPatient() { return []; },
    async create(input) { if (conflict) throw new Error("This practitioner already has an appointment in that time slot."); calls.create.push(input); return { id: "AP-1", ...input }; },
    async update(id, input) { if (conflict) throw new Error("This practitioner already has an appointment in that time slot."); calls.update.push({ id, input }); return { id, ...input }; },
  };
  const patientLookup = { async findById() { return { archivedAt: archived ? "2026-01-01T00:00:00.000Z" : null }; } };
  const practitionerLookup = { async findById() { return practitioner ? { workingHours } : null; } };
  return { service: new AppointmentService(repository, patientLookup, practitionerLookup, {async checkAppointment(){return [];}}), calls };
}

test("create inside working hours does not require acknowledgement", async () => {
  const { service, calls } = makeService();
  await service.create(insideInput);
  assert.equal(calls.create.length, 1);
});

test("create outside working hours is rejected until acknowledged", async () => {
  const { service, calls } = makeService();
  await assert.rejects(() => service.create(outsideInput), (error) => error.message === OUTSIDE_WORKING_HOURS_CODE);
  assert.equal(calls.create.length, 0);

  await service.create(outsideInput, { acknowledgeOutsideWorkingHours: true });
  assert.equal(calls.create.length, 1);
});

test("update outside working hours is rejected until acknowledged", async () => {
  const { service, calls } = makeService();
  await assert.rejects(() => service.update("AP-1", outsideInput), (error) => error.message === OUTSIDE_WORKING_HOURS_CODE);
  assert.equal(calls.update.length, 0);

  await service.update("AP-1", outsideInput, { acknowledgeOutsideWorkingHours: true });
  assert.equal(calls.update.length, 1);
});

test("cancelled appointments are exempt from the working-hours confirmation", async () => {
  const { service, calls } = makeService();
  await service.create({ ...outsideInput, status: "cancelled" });
  assert.equal(calls.create.length, 1);
});

test("archived patients are refused before the working-hours check", async () => {
  const { service } = makeService({ archived: true });
  await assert.rejects(() => service.create(insideInput), (error) => error.message === "PATIENT_ARCHIVED");
});

test("conflicts are still rejected", async () => {
  const { service } = makeService({ conflict: true });
  await assert.rejects(() => service.create(insideInput), (error) => error.message === "This practitioner already has an appointment in that time slot.");
});

test("unknown practitioners are not blocked", async () => {
  const { service, calls } = makeService({ practitioner: false });
  await service.create(outsideInput);
  assert.equal(calls.create.length, 1);
});

test("isOutsideWorkingHours reports the schedule without writing", async () => {
  const { service, calls } = makeService();
  assert.equal(await service.isOutsideWorkingHours(insideInput), false);
  assert.equal(await service.isOutsideWorkingHours(outsideInput), true);
  assert.equal(calls.create.length + calls.update.length, 0);
});
