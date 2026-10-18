import test from "node:test";
import assert from "node:assert/strict";
import { normalizePhone, phonesMatch, validatePhone } from "./phone.ts";

test("normalizes Egyptian national mobile numbers", () => {
  assert.equal(normalizePhone("01001234567"), "+201001234567");
  assert.equal(normalizePhone("0100 123 4567"), "+201001234567");
  assert.equal(normalizePhone("(010) 012-34567"), "+201001234567");
});

test("normalizes explicit international numbers", () => {
  assert.equal(normalizePhone("+20 100 123 4567"), "+201001234567");
  assert.equal(normalizePhone("0020 1001234567"), "+201001234567");
  assert.equal(normalizePhone("+971 50 123 4567"), "+971501234567");
});

test("converts Arabic-Indic and Extended Arabic-Indic digits", () => {
  assert.equal(normalizePhone("\u0660\u0661\u0660\u0660\u0661\u0662\u0663\u0664\u0665\u0666\u0667"), "+201001234567");
  assert.equal(normalizePhone("\u06F0\u06F1\u06F0\u06F0\u06F1\u06F2\u06F3\u06F4\u06F5\u06F6\u06F7"), "+201001234567");
});

test("is idempotent for canonical values", () => {
  assert.equal(normalizePhone("+201001234567"), "+201001234567");
  assert.equal(normalizePhone(normalizePhone("01001234567")), "+201001234567");
});

test("rejects empty, too short, and structurally invalid numbers", () => {
  assert.equal(normalizePhone(""), null);
  assert.equal(normalizePhone("   "), null);
  assert.equal(normalizePhone("123"), null);
  assert.equal(normalizePhone("+0123456789"), null);
  assert.equal(normalizePhone("abc"), null);
});

test("rejects arbitrary letters and symbols instead of stripping them", () => {
  assert.equal(normalizePhone("abc01001234567"), null);
  assert.equal(normalizePhone("+20100abc1234567"), null);
  assert.equal(normalizePhone("0100*1234567"), null);
  assert.equal(normalizePhone("0100#1234567"), null);
  assert.equal(normalizePhone("call 01001234567"), null);
  assert.equal(normalizePhone("01001234567 ext 4"), null);
  assert.equal(normalizePhone("0100\n1234567"), null);
});

test("rejects a misplaced or repeated plus sign", () => {
  assert.equal(normalizePhone("++201001234567"), null);
  assert.equal(normalizePhone("+20+1001234567"), null);
  assert.equal(normalizePhone("0100+1234567"), null);
  assert.equal(normalizePhone("+201001234567+"), null);
});

test("accepts a leading plus after separators and common separators", () => {
  assert.equal(normalizePhone(" (+20) 100-123-4567 "), "+201001234567");
  assert.equal(normalizePhone("0100.123/4567"), "+201001234567");
  assert.equal(normalizePhone("0100\u00A0123\u202F4567"), "+201001234567");
});

test("validates phone input and returns a canonical value", () => {
  assert.deepEqual(validatePhone("01001234567"), { ok: true, value: "+201001234567" });
  assert.deepEqual(validatePhone(""), { ok: true, value: null });
  assert.deepEqual(validatePhone(undefined), { ok: true, value: null });
  assert.deepEqual(validatePhone("123"), { ok: false, code: "PATIENT_PHONE_INVALID" });
});

test("phonesMatch compares normalized values without merging", () => {
  assert.equal(phonesMatch("01001234567", "+20 100 123 4567"), true);
  assert.equal(phonesMatch("01001234567", "01112345678"), false);
  assert.equal(phonesMatch(null, "01001234567"), false);
});
