import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { PrintingService } from "./printingService.ts";

function fixture(count = 1) {
  const patient = {
    id: "p",
    fullName: "Patient",
    phone: "0123",
    dateOfBirth: "2000-01-01",
    sex: "female",
    address: "Address",
    archivedAt: "2026-01-01",
    notes: "GENERAL_PATIENT_SECRET",
    privateNotes: "CONFIDENTIAL_SECRET",
    allergies: ["MEDICAL_SECRET"],
    chronicConditions: "MEDICAL_SECRET",
    currentMedications: "MEDICAL_SECRET",
    measurements: [{ weightKg: 72, medicalValue: "MEDICAL_SECRET" }],
    attachments: [{ title: "ATTACHMENT_SECRET", bytes: "ATTACHMENT_SECRET" }],
  };
  const appointments = Array.from({ length: count }, (_, n) => ({
    id: `a${n}`,
    patientId: `p${n}`,
    practitionerId: "inactive",
    startsAt: "2026-10-14T12:00:00.000Z",
    endsAt: "2026-10-14T12:30:00.000Z",
    status: "completed",
    reason: "Review",
    notes: "GENERAL_APPOINTMENT_SECRET",
    patientName: patient.fullName,
    patientPhone: patient.phone,
    patientArchivedAt: patient.archivedAt,
    practitionerName: "Historical Doctor",
    practitionerIsActive: false,
    privateNotes: "CONFIDENTIAL_SECRET",
    attachments: [{ title: "ATTACHMENT_SECRET", bytes: "ATTACHMENT_SECRET" }],
  }));
  const lookups = [];
  const sources = {
    appointments: {
      async range({ from, to, practitionerId }) {
        return appointments.filter(
          (a) =>
            a.startsAt >= from &&
            a.startsAt < to &&
            (!practitionerId || a.practitionerId === practitionerId),
        );
      },
      async listByPatient() {
        return appointments;
      },
    },
    patients: {
      async findById(id) {
        lookups.push(id);
        return { ...patient, id };
      },
    },
    practitioners: {
      async listIncludingInactive() {
        return [
          { id: "inactive", displayName: "Historical Doctor", isActive: false },
        ];
      },
    },
    settings: {
      async get() {
        return {
          clinicName: "Clinic",
          phone: "01",
          address: "Street",
          extra: "UNPRINTED_EXTRA",
        };
      },
    },
  };
  return { service: new PrintingService(sources), sources, lookups };
}
test("schedule uses joined labels beyond the search cap without patient lookups or note text", async () => {
  const { service, lookups } = fixture(125);
  const job = await service.schedule("2026-10-14", null);
  assert.equal(job.content.appointments.length, 125);
  assert.equal(lookups.length, 0);
  assert.equal(
    job.content.appointments[0].practitionerName,
    "Historical Doctor",
  );
  assert.doesNotMatch(
    JSON.stringify(job),
    /SECRET|notes|privateNotes|UNPRINTED_EXTRA/,
  );
});
test("patient summary includes complete history for archived patients but no content fields", async () => {
  const { service } = fixture(125);
  const job = await service.patient("p");
  assert.equal(job.content.appointments.length, 125);
  assert.ok(job.content.patient.archivedAt);
  assert.doesNotMatch(
    JSON.stringify(job),
    /SECRET|notes|privateNotes|UNPRINTED_EXTRA/,
  );
});
test("schedule sends the selected local day and practitioner and refuses unknown practitioners", async () => {
  const { service, sources } = fixture();
  assert.equal(
    (await service.schedule("2026-10-13", null)).content.appointments.length,
    0,
  );
  assert.equal(
    (await service.schedule("2026-10-14", "inactive")).content.appointments
      .length,
    1,
  );
  let requested;
  sources.appointments.range = async (range) => {
    requested = range;
    return [];
  };
  await service.schedule("2026-10-14", "inactive");
  assert.equal(requested.practitionerId, "inactive");
  assert.ok(requested.from < requested.to);
  await assert.rejects(
    () => service.schedule("2026-10-14", "missing"),
    /PRINT_INCOMPLETE/,
  );
});
test("print components accept only dedicated print types and never import patient or confidential models", () => {
  const directory = new URL("../../../components/printing/", import.meta.url);
  for (const file of readdirSync(directory).filter((file) =>
    file.endsWith(".tsx"),
  )) {
    const source = readFileSync(new URL(file, directory), "utf8");
    assert.doesNotMatch(
      source,
      /private[-_]?notes|\.notes\b|features\/(patients|appointments|medical|attachments)/i,
      file,
    );
  }
  const source = readFileSync(
    new URL("../domain/types.ts", import.meta.url),
    "utf8",
  );
  assert.doesNotMatch(source, /\bnotes\s*[?:]|private[-_]?notes/i);
  assert.doesNotMatch(source, /import[^;]*\b(Patient|Appointment)\b/);
});
