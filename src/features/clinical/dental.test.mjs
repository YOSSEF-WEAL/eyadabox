import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { toothRows, toothFocusIndex } from "./dental.ts";
import { catalogue } from "../specialties/catalogue.ts";
import { draftValues, encodedValues, sessionProgress } from "./values.ts";
test("FDI permanent and primary positions are fixed, unique and match all 52 catalogue choices", () => {
  const ids = toothRows.flat().map(String), choices = catalogue.forms.find((f) => f.id === "tooth_record").fields.find((f) => f.key === "tooth").choices.map((c) => c.value);
  assert.equal(ids.length, 52);assert.equal(new Set(ids).size, 52);assert.deepEqual([...ids].sort(), [...choices].sort());
  assert.deepEqual(toothRows[0].slice(0, 8), [18,17,16,15,14,13,12,11]);assert.deepEqual(toothRows[0].slice(8), [21,22,23,24,25,26,27,28]);
  const chart = readFileSync(new URL("../../components/clinical/ToothChart.tsx", import.meta.url), "utf8");assert.ok(chart.includes('dir="ltr"'));assert.ok(chart.includes("aria-pressed"));assert.ok(chart.includes("option(\"status\""));
});
test("tooth keyboard focus supports arrows and row boundaries without requiring colour", () => {
  assert.equal(toothFocusIndex("ArrowRight", 7, 16), 8);assert.equal(toothFocusIndex("ArrowLeft", 0, 16), 0);assert.equal(toothFocusIndex("ArrowRight", 15, 16), 15);assert.equal(toothFocusIndex("Home", 15, 16), 0);assert.equal(toothFocusIndex("End", 0, 16), 15);
});
test("dental stages, session teeth and dated lab work round-trip through the generic renderer model", () => {
  for (const [id, values] of [["dental_plan", { type: "general", stages: [{ stage: "First", plannedDate: "2026-01-01", done: "yes" }], plannedSessions: 1 }], ["dental_session", { teeth: ["11", "51"], labWork: [{ item: "A", laboratory: "B", shade: "C", sentDate: "2026-01-01", receivedDate: "2026-01-03" }], workDone: "Typed work" }]]) {
    const form = catalogue.forms.find((f) => f.id === id);assert.deepEqual(encodedValues(form.fields, draftValues(form.fields, values)), values);
  }
  assert.deepEqual(sessionProgress({ templateId: "dental_plan", entryCounts: { dental_session: 3 }, values: { plannedSessions: 1 } }), { recorded: 3, remaining: 0 });
});
