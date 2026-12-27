import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { catalogue } from "../specialties/catalogue.ts";
import { ClinicalService } from "./service.ts";
import { draftValues, encodedValues, meaningful, fieldOffered, formLabel, formSuggestions, orderedValues, sessionProgress } from "./values.ts";
import { clinicalError } from "./errors.ts";
import { formIssues, issueText, startingRows } from "./issues.ts";
test("generic values preserve stored numeric precision, zero, multiline text and all nested row keys", () => {
  const template = catalogue.forms.find((f) => f.id === "laser_session");
  const values = { device: "A\nB", areas: [{ area: "arm", fluenceJcm2: 12.125, passes: 0 }] };
  const draft = draftValues(template.fields, values);
  assert.equal(draft.areas[0].fluenceJcm2, "12.125");
  assert.deepEqual(encodedValues(template.fields, draft), values);
  assert.equal(meaningful(0), true);assert.equal(meaningful([{}]), false);
  assert.throws(() => encodedValues(template.fields, { wavelengthNm: "NaN" }), /CLINICAL_INVALID/);
  assert.deepEqual(sessionProgress({ templateId: "therapy_course", entryCounts: { therapy_session: 7, joint_assessment: 2 }, values: { plannedSessions: 5 } }), { recorded: 7, remaining: 0 });
  assert.deepEqual(sessionProgress({ templateId: "therapy_course", entryCounts: {}, values: {} }), { recorded: 0, remaining: null });
});
test("other-specialty and retired fields remain readable and are never silently projected away", () => {
  const template = catalogue.forms.find((f) => f.id === "therapy_course");
  const selection = { primary: "psychiatry", additional: [], revision: 2 };
  assert.equal(fieldOffered(template.fields.find((f) => f.key === "homeProgramme"), selection), false);
  const values = { problem: "A", homeProgramme: "KEEP EXACT\nTEXT" };
  assert.deepEqual(encodedValues(template.fields, draftValues(template.fields, values), values), values);
  assert.equal(formLabel(template, selection), "clinic.specialties.forms.psychiatryTreatmentPlan");
  const retired = template.fields.map((f) => ({ ...f, retired: f.key === "homeProgramme" }));
  assert.equal(encodedValues(retired, { ...values, homeProgramme: "changed" }, values).homeProgramme, values.homeProgramme);
  assert.equal(encodedValues(template.fields, { problem: "A", unknown: "DO_NOT_DROP" }).unknown, "DO_NOT_DROP");
});
test("record services pass explicit entry/course properties and separate read from confirmed write operations", async () => {
  const calls = [], service = new ClinicalService({ list: async (...args) => { calls.push(["list", ...args]); }, saveCourse: async (...args) => { calls.push(["course", ...args]); }, saveEntry: async (...args) => { calls.push(["entry", ...args]); }, delete: async (...args) => { calls.push(["delete", ...args]); } });
  await service.list("p", "earlier", 25);
  assert.deepEqual(calls, [["list", "p", "earlier", 25, undefined]]);
  const input = { patientId: "p", templateId: "examination", valuesJson: '{"complaint":"A"}', recordedAt: "2026-01-01T00:00:00.000Z", courseId: null, appointmentId: null, measurement: null };
  await service.saveEntry({ ...input, role: "admin", templateVersion: 99 });
  assert.deepEqual(calls[1], ["entry", input, undefined]);
});
test("all clinical errors are bilingual and patient clinical sections follow the specified order", () => {
  for (const locale of ["en", "ar"]) {
    const dictionary = JSON.parse(readFileSync(new URL(`../../locales/${locale}/common.json`, import.meta.url), "utf8"));
    for (const code of ["CLINICAL_INVALID", "CLINICAL_STALE", "CLINICAL_FORM_INACTIVE", "CLINICAL_COURSE_CLOSED", "CLINICAL_COURSE_HAS_ENTRIES", "CLINICAL_CONFIRMATION", "MEDICAL_INVALID", "UNKNOWN"]) assert.ok(clinicalError(code, (key) => key.split(".").reduce((node, part) => node?.[part], dictionary)));
  }
  const page = readFileSync(new URL("../../pages/Clinic/PatientDetails.tsx", import.meta.url), "utf8");
  const positions = ["<AllergyBanner", "<ClinicalRecordsPanel", "<MedicalProfilePanel", "<PatientAttachmentsPanel", "<EarlierRecords"].map((text) => page.indexOf(text));
  assert.ok(positions.every((p) => p >= 0));assert.deepEqual(positions, [...positions].sort((a, b) => a - b));
  const profile = readFileSync(new URL("../../components/medical/MedicalProfilePanel.tsx", import.meta.url), "utf8");
  assert.ok(profile.indexOf("<MeasurementTrend") < profile.indexOf("data.profile.chronicConditions"));
});
test("history follows form order and several specialties keep all their suggestions", () => {
  const template = catalogue.forms.find((f) => f.id === "examination");
  assert.deepEqual(orderedValues(template.fields, { assessment: "3", unknown: "x", examination: "2", complaint: "1", plan: "" }).map(([key]) => key), ["complaint", "examination", "assessment", "unknown"]);
  const labs = catalogue.forms.find((f) => f.id === "lab_results");
  const of = (primary, additional = []) => formSuggestions(labs, { primary, additional, revision: 1 })["results.test"];
  const both = of("internal", ["obgyn"]);
  assert.deepEqual(new Set(both), new Set([...of("internal"), ...of("obgyn")]));assert.equal(new Set(both).size, both.length);
});
test("an eye record passes only shared fields to the generic list below its right/left table", () => {
  const card = readFileSync(new URL("../../components/clinical/ClinicalRecordCard.tsx", import.meta.url), "utf8");
  assert.match(card, /Object\.entries\(record\.values\)\.filter\(\(\[key\]\) => !isEyePair\(key\)\)/);
});
test("refused fields are named with the native limits", () => {
  const form = (id) => catalogue.forms.find((f) => f.id === id), on = (primary) => ({ primary, additional: [], revision: 0 });
  const kinds = (id, values, primary, ...rest) => formIssues(form(id), values, on(primary), ...rest).map((i) => i.kind);
  assert.deepEqual(kinds("gynecology_visit", { cycleDays: "1" }, "obgyn"), ["range"]);
  assert.deepEqual(kinds("gynecology_visit", { cycleDays: "28.5" }, "obgyn"), ["whole"]);
  assert.deepEqual(kinds("gynecology_visit", { cycleDays: "28" }, "obgyn"), []);
  assert.deepEqual(kinds("gynecology_visit", { notes: "x" }, "obgyn"), ["empty"]);
  assert.deepEqual(kinds("gynecology_visit", {}, "obgyn", undefined, true), []);
  assert.deepEqual(kinds("pregnancy", { gravida: "1" }, "obgyn", "open"), ["lmpOrEdd"]);
  assert.deepEqual(kinds("eye_examination", { cylinderRight: "-1", axisLeft: "0" }, "ophthalmology"), ["axis", "axis"]);
  assert.deepEqual(kinds("eye_examination", { cylinderRight: "-1", axisRight: "0" }, "ophthalmology"), []);
  assert.deepEqual(kinds("vaccination", { vaccine: "x".repeat(201), givenOn: "2026-01-01" }, "pediatrics"), ["long"]);
  assert.deepEqual(startingRows(form("lab_results").fields), { results: [{}] });
  assert.deepEqual(kinds("lab_results", startingRows(form("lab_results").fields), "general"), ["required"]);
  const [issue] = formIssues(form("lab_results"), { results: [{ value: "5" }] }, on("general"));
  assert.deepEqual([issue.kind, issue.row, issue.labels.length], ["required", 1, 2]);
  for (const locale of ["ar", "en"]) {
    const dictionary = JSON.parse(readFileSync(new URL(`../../locales/${locale}/common.json`, import.meta.url), "utf8"));
    const t = (key, values = {}) => { const text = key.split(".").reduce((n, p) => n?.[p], dictionary); assert.ok(text, key); return text.replace(/\{(\w+)\}/g, (_, n) => values[n]); };
    for (const kind of ["required", "range", "above", "whole", "long", "lmpOrEdd", "axis", "empty"]) assert.ok(!issueText({ labels: [issue.labels[0]], kind, min: 1, max: 9 }, t).includes("undefined"));
  }
});
