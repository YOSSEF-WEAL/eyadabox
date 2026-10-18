import test from "node:test";
import assert from "node:assert/strict";
import { StaffService } from "../services/staffService.ts";

const PASSWORD = "safe-pass-123";

function makeRepository(members = []) {
  const calls = { create: [], update: [], createCredentials: [], resetPassword: [] };
  const store = [...members];
  return {
    calls,
    store,
    async list() { return store; },
    async findById(id) { return store.find((member) => member.id === id) ?? null; },
    async create(input, password = null) { calls.create.push({ input, password }); const member = { id: "ST-NEW", hasCredentials: Boolean(password), ...input }; store.push(member); return member; },
    async update(id, input) { calls.update.push({ id, input }); return { id, hasCredentials: false, ...input }; },
    async createCredentials(id, password) { calls.createCredentials.push({ id, password }); },
    async resetPassword(id, password) { calls.resetPassword.push({ id, password }); },
  };
}

const input = { displayName: "New Staff", username: "new.staff", role: "receptionist", isActive: true };

test("create stores the row and reports no credentials when no password is given", async () => {
  const repository = makeRepository();
  const service = new StaffService(repository);
  const member = await service.create(input);
  assert.equal(repository.calls.create.length, 1);
  assert.equal(repository.calls.create[0].password, null);
  assert.equal(member.hasCredentials, false);
});

test("create passes the password to the atomic repository call and reports it set", async () => {
  const repository = makeRepository();
  const service = new StaffService(repository);
  const member = await service.create(input, { password: PASSWORD });
  assert.equal(repository.calls.create.length, 1);
  assert.equal(repository.calls.create[0].password, PASSWORD);
  assert.equal(repository.calls.create[0].input.username, "new.staff");
  assert.equal(member.hasCredentials, true);
});

test("create validates the password before writing the row", async () => {
  const repository = makeRepository();
  const service = new StaffService(repository);
  await assert.rejects(() => service.create(input, { password: "short" }), (error) => error.message === "STAFF_PASSWORD_WEAK");
  assert.equal(repository.calls.create.length, 0);
});

test("update refuses to remove the last active administrator", async () => {
  const admin = { id: "ST-1", displayName: "Admin", username: "admin", role: "admin", isActive: true, hasCredentials: true, createdAt: "", updatedAt: "" };
  const repository = makeRepository([admin]);
  const service = new StaffService(repository);
  await assert.rejects(
    () => service.update("ST-1", { ...input, role: "admin", isActive: false }),
    (error) => error.message === "STAFF_LAST_ACTIVE_ADMIN_REQUIRED",
  );
  assert.equal(repository.calls.update.length, 0);
});

test("setPassword creates credentials when missing and resets when present", async () => {
  const withoutCredentials = makeRepository([{ id: "ST-2", role: "receptionist", isActive: true, hasCredentials: false }]);
  await new StaffService(withoutCredentials).setPassword("ST-2", PASSWORD);
  assert.equal(withoutCredentials.calls.createCredentials.length, 1);
  assert.equal(withoutCredentials.calls.resetPassword.length, 0);

  const withCredentials = makeRepository([{ id: "ST-3", role: "receptionist", isActive: true, hasCredentials: true }]);
  await new StaffService(withCredentials).setPassword("ST-3", PASSWORD);
  assert.equal(withCredentials.calls.resetPassword.length, 1);
  assert.equal(withCredentials.calls.createCredentials.length, 0);
});

test("setPassword rejects weak passwords and unknown members without calling the repository", async () => {
  const repository = makeRepository([{ id: "ST-4", role: "receptionist", isActive: true, hasCredentials: true }]);
  const service = new StaffService(repository);
  await assert.rejects(() => service.setPassword("ST-4", "short"), (error) => error.message === "STAFF_PASSWORD_WEAK");
  await assert.rejects(() => service.setPassword("ST-404", PASSWORD), (error) => error.message === "STAFF_NOT_FOUND");
  assert.equal(repository.calls.resetPassword.length, 0);
});
