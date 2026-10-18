import test from "node:test";
import assert from "node:assert/strict";
import { STAFF_PASSWORD_MAX_LENGTH, validateNewPassword, validateStaffMemberInput } from "./validation.ts";

test("normalizes staff input and validates the role", () => {
  const result = validateStaffMemberInput({ displayName: "  Mona  ", username: " MONA ", role: "receptionist", isActive: true });
  assert.equal(result.displayName, "Mona");
  assert.equal(result.username, "mona");
  assert.throws(() => validateStaffMemberInput({ displayName: "Mona", username: "mona", role: "owner", isActive: true }), (error) => error.message === "STAFF_ROLE_INVALID");
});

test("rejects empty names and malformed usernames", () => {
  assert.throws(() => validateStaffMemberInput({ displayName: "  ", username: "mona", role: "admin", isActive: true }), (error) => error.message === "STAFF_NAME_REQUIRED");
  assert.throws(() => validateStaffMemberInput({ displayName: "Mona", username: "no spaces", role: "admin", isActive: true }), (error) => error.message === "STAFF_USERNAME_INVALID");
});

test("enforces the native password policy of 10-200 characters", () => {
  validateNewPassword("0123456789");
  validateNewPassword("x".repeat(STAFF_PASSWORD_MAX_LENGTH));
  assert.throws(() => validateNewPassword("short"), (error) => error.message === "STAFF_PASSWORD_WEAK");
  assert.throws(() => validateNewPassword("x".repeat(STAFF_PASSWORD_MAX_LENGTH + 1)), (error) => error.message === "STAFF_PASSWORD_WEAK");
});
