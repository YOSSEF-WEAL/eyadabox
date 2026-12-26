import type { TimeOffRepository } from "./timeOffRepository";
import type {
  AffectedAppointment,
  PeriodInput,
  ReviewedAppointment,
  TimeOff,
  TimeOffFilter,
} from "../domain/types";
import { touchesPeriod, validatePeriod } from "../domain/dates";
import { BrowserPractitionerRepository } from "../../practitioners/data/browserPractitionerRepository";
import { BrowserPatientRepository } from "../../patients/data/browserPatientRepository";
import type { Appointment } from "../../appointments/domain/types";
const KEY = "clinic-desk.demo-time-off";
function read(): TimeOff[] {
  return JSON.parse(localStorage.getItem(KEY) ?? "[]");
}
function appointments(): Appointment[] {
  return JSON.parse(
    localStorage.getItem("clinic-desk.demo-appointments") ?? "[]",
  );
}
export class BrowserTimeOffRepository implements TimeOffRepository {
  async list({ practitionerId, from, through }: TimeOffFilter) {
    return read()
      .filter(
        (p) =>
          (!practitionerId || p.practitionerId === practitionerId) &&
          (!from || !through || (p.lastDate >= from && p.firstDate <= through)),
      )
      .sort(
        (a, b) =>
          a.firstDate.localeCompare(b.firstDate) || a.id.localeCompare(b.id),
      );
  }
  async preview(input: PeriodInput): Promise<AffectedAppointment[]> {
    validatePeriod(input);
    const patients = new BrowserPatientRepository();
    return Promise.all(
      appointments()
        .filter(
          (a) =>
            a.practitionerId === input.practitionerId &&
            ["scheduled", "confirmed", "arrived"].includes(a.status) &&
            touchesPeriod(
              a.startsAt,
              a.endsAt,
              input.firstDate,
              input.lastDate,
            ),
        )
        .sort((a, b) => a.id.localeCompare(b.id))
        .map(async (a) => ({
          id: a.id,
          patientName:
            (await patients.findById(a.patientId))?.fullName ?? a.patientId,
          startsAt: a.startsAt,
          endsAt: a.endsAt,
          status: a.status,
          updatedAt: a.updatedAt,
        })),
    );
  }
  async save(
    input: PeriodInput,
    reviewed: ReviewedAppointment[],
    existing?: TimeOff,
  ) {
    validatePeriod(input);
    const all = read();
    if (
      existing &&
      !all.some((p) => p.id === existing.id && p.revision === existing.revision)
    )
      throw new Error("TIME_OFF_STALE");
    if (
      all.some(
        (p) =>
          p.id !== existing?.id &&
          p.practitionerId === input.practitionerId &&
          p.firstDate <= input.lastDate &&
          p.lastDate >= input.firstDate,
      )
    )
      throw new Error("TIME_OFF_OVERLAP");
    const preview = await this.preview(input);
    if (JSON.stringify(preview) !== JSON.stringify(reviewed))
      throw new Error("TIME_OFF_PREVIEW_STALE");
    const practitioner = (
      await new BrowserPractitionerRepository().list(true)
    ).find((p) => p.id === input.practitionerId);
    if (!practitioner) throw new Error("DATA_NOT_FOUND");
    const record: TimeOff = {
      id: existing?.id ?? crypto.randomUUID(),
      ...input,
      reason: input.reason?.trim() || null,
      practitionerName: practitioner.displayName,
      revision: (existing?.revision ?? 0) + 1,
    };
    localStorage.setItem(
      KEY,
      JSON.stringify([...all.filter((p) => p.id !== record.id), record]),
    );
    return record;
  }
  async delete(record: TimeOff) {
    const all = read();
    if (!all.some((p) => p.id === record.id && p.revision === record.revision))
      throw new Error("TIME_OFF_STALE");
    localStorage.setItem(
      KEY,
      JSON.stringify(all.filter((p) => p.id !== record.id)),
    );
  }
  async checkAppointment(
    practitionerId: string,
    startsAt: string,
    endsAt: string,
  ) {
    return read().filter(
      (p) =>
        p.practitionerId === practitionerId &&
        touchesPeriod(startsAt, endsAt, p.firstDate, p.lastDate),
    );
  }
}
