import type { Appointment } from "../../appointments/domain/types";
import { BrowserPatientRepository } from "../../patients/data/browserPatientRepository";
import { BrowserPractitionerRepository } from "../../practitioners/data/browserPractitionerRepository";
import type { QueueRow, QueueActionInput } from "../domain/types";
import type { QueueRepository } from "./queueRepository";
const KEY = "clinic-desk.demo-queue",
  APPOINTMENTS = "clinic-desk.demo-appointments";
interface Entry {
  appointmentId: string;
  arrivedAt: string | null;
  position: number;
  calledAt: string | null;
  closedAt: string | null;
  revision: number;
}
function readAppointments(): Appointment[] {
  return JSON.parse(localStorage.getItem(APPOINTMENTS) ?? "[]");
}
function readQueue(): Entry[] {
  return JSON.parse(localStorage.getItem(KEY) ?? "[]");
}
export function syncBrowserQueue(appointmentId: string, status: string) {
  const all = readQueue(),
    existing = all.find((q) => q.appointmentId === appointmentId),
    now = new Date().toISOString();
  if (status === "arrived") {
    if (existing && !existing.closedAt) existing.revision++;
    else {
      const value: Entry = {
        appointmentId,
        arrivedAt: now,
        position: Math.max(0, ...all.map((q) => q.position)) + 1024,
        calledAt: null,
        closedAt: null,
        revision: (existing?.revision ?? 0) + 1,
      };
      if (existing) Object.assign(existing, value);
      else all.push(value);
    }
  } else if (existing && !existing.closedAt) {
    existing.closedAt = now;
    existing.calledAt = null;
    existing.revision++;
  }
  localStorage.setItem(KEY, JSON.stringify(all));
}
export class BrowserQueueRepository implements QueueRepository {
  async load(
    from: string,
    to: string,
    practitionerId: string | null,
  ): Promise<QueueRow[]> {
    const appointments = readAppointments(),
      all = readQueue();
    // Upgrade legacy demo arrivals without inventing an arrival time.
    for (const a of [...appointments].sort(
      (a, b) =>
        a.startsAt.localeCompare(b.startsAt) || a.id.localeCompare(b.id),
    ))
      if (a.status === "arrived" && !all.some((q) => q.appointmentId === a.id))
        all.push({
          appointmentId: a.id,
          arrivedAt: null,
          position: Math.max(0, ...all.map((q) => q.position)) + 1024,
          calledAt: null,
          closedAt: null,
          revision: 1,
        });
    localStorage.setItem(KEY, JSON.stringify(all));
    const practitioners = await new BrowserPractitionerRepository().list(true),
      patients = new BrowserPatientRepository();
    return Promise.all(
      appointments
        .filter(
          (a) =>
            (!practitionerId || a.practitionerId === practitionerId) &&
            ((a.status === "arrived" &&
              !all.find((q) => q.appointmentId === a.id)?.closedAt) ||
              (a.startsAt >= from &&
                a.startsAt < to &&
                ["scheduled", "confirmed"].includes(a.status))),
        )
        .map(async (a) => {
          const q = all.find((q) => q.appointmentId === a.id);
          return {
            appointmentId: a.id,
            patientId: a.patientId,
            patientName:
              (await patients.findById(a.patientId))?.fullName ?? a.patientId,
            practitionerId: a.practitionerId,
            practitionerName:
              practitioners.find((p) => p.id === a.practitionerId)
                ?.displayName ?? a.practitionerId,
            startsAt: a.startsAt,
            status: a.status,
            updatedAt: a.updatedAt,
            arrivedAt: q?.arrivedAt ?? null,
            calledAt: q?.calledAt ?? null,
            position: q?.position ?? null,
            revision: q?.revision ?? null,
          };
        }),
    ).then((rows) =>
      rows.sort(
        (a, b) =>
          (a.status === "arrived" ? a.position ?? 0 : Infinity) - (b.status === "arrived" ? b.position ?? 0 : Infinity) ||
          a.startsAt.localeCompare(b.startsAt) ||
          a.appointmentId.localeCompare(b.appointmentId),
      ),
    );
  }
  async act(input: QueueActionInput) {
    const appointments = readAppointments(),
      all = readQueue(),
      a = appointments.find((a) => a.id === input.appointmentId),
      q = all.find((q) => q.appointmentId === input.appointmentId);
    if (
      !a ||
      a.status !== input.expectedStatus ||
      a.updatedAt !== input.expectedUpdatedAt ||
      (q?.revision ?? null) !== input.expectedRevision ||
      (input.practitionerId && a.practitionerId !== input.practitionerId)
    )
      throw new Error("QUEUE_STALE");
    if (["arrive", "complete", "no_show"].includes(input.action)) {
      if (
        (input.action === "arrive" &&
          !["scheduled", "confirmed"].includes(a.status)) ||
        (input.action === "complete" && a.status !== "arrived") ||
        (input.action === "no_show" &&
          !["scheduled", "confirmed", "arrived"].includes(a.status))
      )
        throw new Error("QUEUE_STALE");
      a.status =
        input.action === "arrive"
          ? "arrived"
          : input.action === "complete"
            ? "completed"
            : "no_show";
      a.updatedAt = new Date().toISOString();
      localStorage.setItem(APPOINTMENTS, JSON.stringify(appointments));
      syncBrowserQueue(a.id, a.status);
      return;
    }
    if (!q || q.closedAt || a.status !== "arrived")
      throw new Error("QUEUE_STALE");
    if (input.action === "call" || input.action === "return") {
      if (
        (input.action === "call" && q.calledAt) ||
        (input.action === "return" && !q.calledAt)
      )
        throw new Error("QUEUE_STALE");
      q.calledAt = input.action === "call" ? new Date().toISOString() : null;
      q.revision++;
    } else {
      if (q.calledAt) throw new Error("QUEUE_STALE");
      const waiting = all
        .filter(
          (q) =>
            !q.closedAt &&
            !q.calledAt &&
            appointments.some(
              (a) =>
                a.id === q.appointmentId &&
                a.status === "arrived" &&
                (!input.practitionerId ||
                  a.practitionerId === input.practitionerId),
            ),
        )
        .sort(
          (a, b) =>
            a.position - b.position ||
            a.appointmentId.localeCompare(b.appointmentId),
        );
      const index = waiting.findIndex(
          (p) => p.appointmentId === q.appointmentId,
        ),
        neighbor = waiting[index + (input.action === "up" ? -1 : 1)];
      if (
        !neighbor ||
        neighbor.appointmentId !== input.neighbor?.appointmentId ||
        neighbor.revision !== input.neighbor.revision
      )
        throw new Error("QUEUE_STALE");
      [q.position, neighbor.position] = [neighbor.position, q.position];
      q.revision++;
      neighbor.revision++;
    }
    localStorage.setItem(KEY, JSON.stringify(all));
  }
}
