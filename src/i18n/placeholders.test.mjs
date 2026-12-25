import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// i18next is configured with single-brace placeholders, so {{name}} would be shown to the user as is.
for (const locale of ["en", "ar"]) {
  test(`${locale} translations use single-brace placeholders`, () => {
    const text = readFileSync(new URL(`../locales/${locale}/common.json`, import.meta.url), "utf8");
    assert.deepEqual(text.match(/\{\{\w+\}\}/g) ?? [], []);
  });
}
