import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { backupLabel } from "./label.ts";
for (const locale of ["en", "ar"]) test(`backup labels show type, date and size in ${locale}`, () => {
  const dictionary = JSON.parse(readFileSync(new URL(`../../../locales/${locale}/common.json`, import.meta.url), "utf8"));
  const t = (key, values = {}) => { const text = key.split(".").reduce((node, part) => node?.[part], dictionary); assert.ok(text, key); return text.replace(/\{(\w+)\}/g, (_, name) => values[name]); };
  const createdAt = Date.UTC(2026, 11, 27, 10);
  const labels = ["auto", "upgrade", "manual", "safety", "other"].map((kind) => backupLabel({ name: "clinic-desk-1.db", kind, createdAt, sizeBytes: 1_250_000 }, t, locale));
  assert.equal(new Set(labels).size, 5);
  for (const label of labels) { assert.ok(!label.includes("clinic-desk")); assert.match(label, locale === "ar" ? /١٫٣|١٫٢/ : /1\.[23]/); }
  assert.ok(backupLabel({ name: "clinic-desk-mine.db", kind: "other", createdAt: null, sizeBytes: null }, t, locale).endsWith("clinic-desk-mine.db"));
  for (const key of ["autoDescription", "autoLast", "autoNone", "autoFailed", "upgradeFailed", "sameDevice", "openSettings"]) t(`clinic.backups.${key}`);
});
