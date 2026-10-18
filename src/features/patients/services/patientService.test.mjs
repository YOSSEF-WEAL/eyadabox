import test from "node:test";
import assert from "node:assert/strict";
import { PatientService, DUPLICATE_PHONE_CODE } from "../services/patientService.ts";

function makeRepository({ duplicates = [] } = {}) {
  const calls = { create: [], update: [], searches: [] };
  const repository = {
    async create(input) { calls.create.push(input); return { id: "PT-NEW", archivedAt: null, ...input }; },
    async update(id, input) { calls.update.push({ id, input }); return { id, archivedAt: null, ...input }; },
    async findById() { return null; },
    async search(query, mode) { calls.searches.push({ query, mode }); return []; },
    async findByNormalizedPhone() { return duplicates; },
    async recent() { return []; },
    async archive() {},
  };
  return { repository, calls };
}

test("rejects a duplicate phone unless explicitly acknowledged", async () => {
  const duplicate = { id: "PT-1", fullName: "Existing Patient" };
  const { repository, calls } = makeRepository({ duplicates: [duplicate] });
  const service = new PatientService(repository);

  await assert.rejects(
    () => service.create({ fullName: "New", phone: "01001234567" }),
    (error) => error.message === DUPLICATE_PHONE_CODE,
  );
  assert.equal(calls.create.length, 0, "record is not written when the duplicate is unconfirmed");

  await service.create({ fullName: "New", phone: "01001234567" }, { acknowledgeDuplicatePhone: true });
  assert.equal(calls.create.length, 1);
  assert.equal(calls.create[0].phone, "+201001234567");
});

test("allows a unique phone without acknowledgement", async () => {
  const { repository, calls } = makeRepository({ duplicates: [] });
  const service = new PatientService(repository);
  await service.create({ fullName: "New", phone: "01001234567" });
  assert.equal(calls.create.length, 1);
});

test("update excludes the patient being edited from duplicate checks", async () => {
  const { repository, calls } = makeRepository({ duplicates: [] });
  const service = new PatientService(repository);
  await service.update("PT-9", { fullName: "Edit", phone: "+201001234567" });
  assert.equal(calls.update[0].id, "PT-9");
});

test("update rejects duplicate phone when unacknowledged", async () => {
  const { repository } = makeRepository({ duplicates: [{ id: "PT-1", fullName: "Existing" }] });
  const service = new PatientService(repository);
  await assert.rejects(() => service.update("PT-9", { fullName: "Edit", phone: "01001234567" }), (error) => error.message === DUPLICATE_PHONE_CODE);
});

test("findDuplicatesByPhone ignores empty or unparseable values", async () => {
  const { repository } = makeRepository({ duplicates: [{ id: "PT-1" }] });
  const service = new PatientService(repository);
  assert.deepEqual(await service.findDuplicatesByPhone(""), []);
  assert.deepEqual(await service.findDuplicatesByPhone("abc"), []);
});

test("search forwards the requested mode", async () => {
  const { repository, calls } = makeRepository();
  const service = new PatientService(repository);
  await service.search("PT-1", "id");
  assert.deepEqual(calls.searches[0], { query: "PT-1", mode: "id" });
});
