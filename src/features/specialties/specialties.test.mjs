import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import ts from "typescript";
import { catalogue, validSelection, sameSelection, activeForms, offeredMeasurements } from "./catalogue.ts";
import { SpecialtyService } from "./service.ts";
import { specialtyError } from "./errors.ts";

const dictionary = (locale) => JSON.parse(readFileSync(new URL(`../../locales/${locale}/common.json`, import.meta.url), "utf8"));
const lookup = (root, key) => key.split(".").reduce((node, part) => node?.[part], root);
test("the shared catalogue has 16 specialties, 35 versioned forms and all bilingual field, unit, option and suggestion keys", () => {
  assert.equal(catalogue.specialties.length, 16);
  assert.equal(catalogue.forms.length, 35);
  assert.equal(catalogue.measurements.length, 20);
  for (const locale of ["en", "ar"]) {
    const root = dictionary(locale);
    function walk(value) {
      if (typeof value === "string" && value.startsWith("clinic.specialties.")) {
        assert.equal(typeof lookup(root, value), "string", `${locale}: ${value}`);
        assert.ok(lookup(root, value).trim());
      } else if (value && typeof value === "object") Object.values(value).forEach(walk);
    }
    walk(catalogue);
  }
  function keys(value) { return Object.entries(value).flatMap(([key, v]) => typeof v === "object" ? keys(v).map((part) => `${key}.${part}`) : [key]).sort(); }
  assert.deepEqual(keys(dictionary("en").clinic.specialties), keys(dictionary("ar").clinic.specialties));
  // The JSON must satisfy the TS types without a runtime cast masking drift.
  const literal = readFileSync(new URL("./catalogue.json", import.meta.url), "utf8");
  const types = readFileSync(new URL("./types.ts", import.meta.url), "utf8");
  const source = `${types}\nconst checked: Catalogue = ${literal};`;
  const name = "/catalogue-check.ts";
  const options = { noEmit: true, strict: true, skipLibCheck: true, types: [] };
  const host = ts.createCompilerHost(options);
  const readSource = host.getSourceFile;
  host.getSourceFile = (file, language, ...rest) => file === name ? ts.createSourceFile(file, source, language, true) : readSource(file, language, ...rest);
  const program = ts.createProgram([name], options, host);
  assert.deepEqual(ts.getPreEmitDiagnostics(program).map((d) => ts.flattenDiagnosticMessageText(d.messageText, "\n")), []);
  const native = readFileSync(new URL("../../../src-tauri/src/data/specialties.rs", import.meta.url), "utf8");
  assert.ok(native.includes('include_str!("../../../src/features/specialties/catalogue.json")'));
});
test("selection bounds, duplicates and ordered unions exactly follow the catalogue", () => {
  for (const value of [
    { primary: "", additional: [] }, { primary: "unknown", additional: [] },
    { primary: "general", additional: ["general"] }, { primary: "general", additional: ["dental", "dental"] },
    { primary: "general", additional: ["dental", "ent", "urology", "nutrition", "obgyn", "internal"] },
  ]) assert.equal(validSelection(value), false);
  assert.equal(validSelection({ primary: "general", additional: ["dental", "ent", "urology", "nutrition", "obgyn"] }), true);
  const saved = { primary: "general", additional: ["dental", "ent"] };
  assert.equal(sameSelection(saved, { primary: "general", additional: ["ent", "dental"] }), true);
  assert.equal(sameSelection(saved, { primary: "dental", additional: ["general", "ent"] }), false);
  assert.equal(sameSelection(saved, { primary: "general", additional: ["dental"] }), false);
  assert.deepEqual(activeForms({ primary: "physiotherapy", additional: ["psychiatry"] }), ["scale_score", "therapy_course", "joint_assessment", "therapy_session"]);
  assert.deepEqual(offeredMeasurements({ primary: "ophthalmology", additional: [] }), ["systolic", "diastolic", "glucoseMgDl"]);
  assert.deepEqual(offeredMeasurements({ primary: "ophthalmology", additional: ["dental"] }), ["systolic", "diastolic", "pulse", "glucoseMgDl"]);
  for (const form of catalogue.forms) {
    assert.equal(form.version, 1);
    assert.equal(new Set(form.fields.map((f) => f.key)).size, form.fields.length);
    assert.equal(form.fields.find((f) => f.key === "notes").type, "long");
  }
});
test("preview and confirm are distinct, invalid input never writes and services project selection IDs only", async () => {
  const calls = [];
  const service = new SpecialtyService({
    get: async () => ({ primary: "general", additional: [], revision: 1 }),
    preview: async (input, revision) => { calls.push(["preview", input, revision]); return { revision, added: [], hidden: [], addedMeasurements: [], hiddenMeasurements: [] }; },
    save: async (input, revision) => { calls.push(["save", input, revision]); return { ...input, revision: revision + 1 }; },
  });
  const input = { primary: "dental", additional: [], patientValue: "MUST_NOT_CROSS" };
  await service.preview(input, 1);
  assert.deepEqual(calls, [["preview", { primary: "dental", additional: [] }, 1]]);
  await service.save(input, 1);
  assert.deepEqual(calls[1], ["save", { primary: "dental", additional: [] }, 1]);
  assert.throws(() => service.save({ primary: "unknown", additional: [] }, 1), /SPECIALTY_INVALID/);
  assert.throws(() => service.save(input, 0), /SPECIALTY_INVALID/);
  assert.equal(calls.length, 2);
});
test("setup transmits the required choice, has no default and stale refusals have complete bilingual messages", () => {
  for (const locale of ["en", "ar"]) {
    const root = dictionary(locale);
    for (const code of ["SPECIALTY_INVALID", "SPECIALTY_STALE", "UNKNOWN"]) {
      assert.ok(specialtyError(code, (key) => lookup(root, key)));
    }
  }
  const screen = readFileSync(new URL("../../pages/AuthPages/ClinicAuth.tsx", import.meta.url), "utf8");
  assert.ok(screen.includes('[specialty,setSpecialty]=useState("")'));
  assert.ok(screen.includes("auth.setup(name,username,password,specialty)"));
  const service = readFileSync(new URL("../auth/services/authService.ts", import.meta.url), "utf8");
  assert.ok(service.includes("password, specialtyId }"));
});
