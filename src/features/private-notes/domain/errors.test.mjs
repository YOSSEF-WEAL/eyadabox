import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { privateNotesErrorKey } from "./errors.ts";

const codes = ["AUTH_INVALID_CREDENTIALS", "AUTH_ACCOUNT_LOCKED", "AUTH_PASSWORD_WEAK", "NOTES_LOCKED", "NOTES_FORBIDDEN", "NOTES_EDIT_FORBIDDEN", "NOTES_ACCESS_REQUIRED", "NOTES_ALREADY_ENABLED", "NOTES_CODE_INVALID", "NOTES_KEY_DAMAGED", "NOTES_RECOVERY_INVALID", "NOTES_STAFF_INELIGIBLE", "PATIENT_ARCHIVED"];

for (const locale of ["en", "ar"]) {
  test(`every private-notes error has a ${locale} message`, () => {
    const dictionary = JSON.parse(readFileSync(new URL(`../../../locales/${locale}/common.json`, import.meta.url), "utf8"));
    const translate = (key) => key.split(".").reduce((value, part) => value?.[part], dictionary);
    const generic = translate(privateNotesErrorKey(new Error("anything else")));
    assert.ok(generic);
    for (const code of codes) {
      const message = translate(privateNotesErrorKey(new Error(code)));
      assert.ok(message, code);
      assert.notEqual(message, generic, code);
    }
  });
}
