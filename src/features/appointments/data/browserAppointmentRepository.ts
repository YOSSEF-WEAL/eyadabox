import type {
  Appointment,
  AppointmentRange,
  AppointmentRow,
  SaveAppointmentInput,
} from "../domain/types";
import type { AppointmentRepository } from "./appointmentRepository";
import { BrowserPatientRepository } from "../../patients/data/browserPatientRepository";
import { BrowserPractitionerRepository } from "../../practitioners/data/browserPractitionerRepository";
import { syncBrowserQueue } from "../../queue/data/browserQueueRepository";

const STORAGE_KEY = "clinic-desk.demo-appointments";

const demoAppointments: Appointment[] = [
  {
    id: "AP-1001",
    seriesId: null,
    patientId: "PT-1001",
    practitionerId: "DR-1001",
    startsAt: "2026-10-14T09:00:00.000Z",
    endsAt: "2026-10-14T09:30:00.000Z",
    status: "confirmed",
    reason: "Follow-up visit",
    notes: null,
    createdAt: "2026-10-13T10:00:00.000Z",
    updatedAt: "2026-10-13T10:00:00.000Z",
  },
  {
    id: "AP-1002",
    seriesId: null,
    patientId: "PT-1002",
    practitionerId: "DR-1002",
    startsAt: "2026-10-14T10:00:00.000Z",
    endsAt: "2026-10-14T10:30:00.000Z",
    status: "scheduled",
    reason: "Initial consultation",
    notes: null,
    createdAt: "2026-10-13T11:00:00.000Z",
    updatedAt: "2026-10-13T11:00:00.000Z",
  },
];

function readAppointments(): Appointment[] {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (!saved) {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(demoAppointments));
    return [...demoAppointments];
  }
  return (JSON.parse(saved) as Appointment[]).map((a) => ({
    ...a,
    seriesId: a.seriesId ?? null,
  }));
}

function writeAppointments(appointments: Appointment[]) {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(appointments));
}

function overlaps(
  appointment: Appointment,
  input: SaveAppointmentInput,
  excludedId?: string,
) {
  return (
    appointment.id !== excludedId &&
    appointment.practitionerId === input.practitionerId &&
    appointment.status !== "cancelled" &&
    input.status !== "cancelled" &&
    new Date(appointment.startsAt) < new Date(input.endsAt) &&
    new Date(input.startsAt) < new Date(appointment.endsAt)
  );
}

export class BrowserAppointmentRepository implements AppointmentRepository {
  private async joined(values: Appointment[]): Promise<AppointmentRow[]> {
    const patients = new BrowserPatientRepository();
    const practitioners = await new BrowserPractitionerRepository().list(true);
    return Promise.all(
      values
        .sort(
          (a, b) =>
            a.startsAt.localeCompare(b.startsAt) || a.id.localeCompare(b.id),
        )
        .map(async (a) => {
          const p = await patients.findById(a.patientId);
          const r = practitioners.find((r) => r.id === a.practitionerId);
          if (!p || !r) throw new Error("DATA_NOT_FOUND");
          return {
            id: a.id,
            patientId: a.patientId,
            practitionerId: a.practitionerId,
            startsAt: a.startsAt,
            endsAt: a.endsAt,
            status: a.status,
            reason: a.reason,
            createdAt: a.createdAt,
            updatedAt: a.updatedAt,
            seriesId: a.seriesId ?? null,
            patientName: p.fullName,
            patientPhone: p.phone,
            patientArchivedAt: p.archivedAt,
            practitionerName: r.displayName,
            practitionerIsActive: r.isActive,
          };
        }),
    );
  }
  async range({ from, to, practitionerId }: AppointmentRange) {
    return this.joined(
      readAppointments().filter(
        (a) =>
          a.startsAt >= from &&
          a.startsAt < to &&
          (!practitionerId || a.practitionerId === practitionerId),
      ),
    );
  }
  async dashboard(range: AppointmentRange) {
    const next = readAppointments()
      .filter(
        (a) =>
          a.startsAt >= range.from &&
          a.status !== "cancelled" &&
          a.status !== "completed",
      )
      .sort(
        (a, b) =>
          a.startsAt.localeCompare(b.startsAt) || a.id.localeCompare(b.id),
      )
      .slice(0, 5);
    return {
      today: await this.range(range),
      next: await this.joined(next),
      registeredPatients:
        await new BrowserPatientRepository().countCreatedBetween(
          range.from,
          range.to,
        ),
    };
  }
  async notifications(through: string) {
    return this.joined(
      readAppointments().filter(
        (a) =>
          (a.status === "scheduled" || a.status === "confirmed") &&
          a.startsAt <= through,
      ),
    );
  }
  async findById(id: string) {
    return readAppointments().find((a) => a.id === id) ?? null;
  }

  async search(query: string): Promise<Appointment[]> {
    const value = query.trim().toLocaleLowerCase();
    return readAppointments()
      .filter(
        (appointment) =>
          !value ||
          (appointment.reason ?? "").toLocaleLowerCase().includes(value),
      )
      .sort((first, second) => second.startsAt.localeCompare(first.startsAt))
      .slice(0, 20);
  }

  async listByPatient(patientId: string): Promise<Appointment[]> {
    return readAppointments()
      .filter((appointment) => appointment.patientId === patientId)
      .sort((first, second) => second.startsAt.localeCompare(first.startsAt));
  }

  async create(input: SaveAppointmentInput): Promise<Appointment> {
    const appointments = readAppointments();
    if (appointments.some((appointment) => overlaps(appointment, input)))
      throw new Error(
        "This practitioner already has an appointment in that time slot.",
      );
    const now = new Date().toISOString();
    const appointment: Appointment = {
      id: `AP-${String(1000 + appointments.length + 1).padStart(4, "0")}`,
      patientId: input.patientId,
      practitionerId: input.practitionerId,
      startsAt: input.startsAt,
      endsAt: input.endsAt,
      status: input.status,
      reason: input.reason ?? null,
      notes: input.notes ?? null,
      createdAt: now,
      updatedAt: now,
      seriesId: null,
    };
    writeAppointments([...appointments, appointment]);
    syncBrowserQueue(appointment.id, appointment.status);
    return appointment;
  }

  async update(id: string, input: SaveAppointmentInput): Promise<Appointment> {
    const appointments = readAppointments();
    const index = appointments.findIndex(
      (appointment) => appointment.id === id,
    );
    if (index === -1) throw new Error("Appointment was not found.");
    if (appointments.some((appointment) => overlaps(appointment, input, id)))
      throw new Error(
        "This practitioner already has an appointment in that time slot.",
      );
    const updated = {
      ...appointments[index],
      ...input,
      reason: input.reason ?? null,
      notes: input.notes ?? null,
      updatedAt: new Date().toISOString(),
    };
    appointments[index] = updated;
    writeAppointments(appointments);
    syncBrowserQueue(updated.id, updated.status);
    return updated;
  }
}
