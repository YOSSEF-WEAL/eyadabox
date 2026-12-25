import test from "node:test";
import assert from "node:assert/strict";
import { validatePatientInput } from "./validation.ts";

test("accepts a patient without a phone", () => {
  const result = validatePatientInput({ fullName: "  Sara  ", phone: "" });
  assert.equal(result.fullName, "Sara");
  assert.equal(result.phone, undefined);
});

test("treats a blank date of birth as not provided", () => {
  assert.equal(validatePatientInput({ fullName: "Sara", dateOfBirth: "" }).dateOfBirth, undefined);
});

test("stores the normalized phone and trims optional text", () => {
  const result = validatePatientInput({ fullName: "Sara", phone: "01001234567", address: " Cairo ", notes: " hi " });
  assert.equal(result.phone, "+201001234567");
  assert.equal(result.address, "Cairo");
  assert.equal(result.notes, "hi");
});

test("rejects an invalid phone without dropping the rest of the form", () => {
  assert.throws(() => validatePatientInput({ fullName: "Sara", phone: "12" }), (error) => error.message === "PATIENT_PHONE_INVALID");
});

test("keeps the existing name and date-of-birth rules", () => {
  assert.throws(() => validatePatientInput({ fullName: "   " }));
  const future = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10);
  assert.throws(() => validatePatientInput({ fullName: "Sara", dateOfBirth: future }));
});
