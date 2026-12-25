import type { Appointment } from "../../appointments/domain/types";
import type { ClinicReport } from "../../reports/domain/types";
import { buildLocalDays } from "../../reports/domain/dateRange.ts";
import type {
  PrintAppointment,
  PrintClinic,
  PrintJob,
  PrintPatient,
} from "../domain/types";

interface Sources {
  appointments: {
    list(): Promise<Appointment[]>;
    listByPatient(id: string): Promise<Appointment[]>;
  };
  patients: { findById(id: string): Promise<PrintPatient | null> };
  practitioners: {
    listIncludingInactive(): Promise<{ id: string; displayName: string }[]>;
  };
  settings: { get(): Promise<PrintClinic> };
}
function clinic(value: PrintClinic): PrintClinic {
  return {
    clinicName: value.clinicName,
    phone: value.phone,
    address: value.address,
  };
}
function patient(value: PrintPatient): PrintPatient {
  return {
    id: value.id,
    fullName: value.fullName,
    phone: value.phone,
    dateOfBirth: value.dateOfBirth,
    sex: value.sex,
    address: value.address,
    archivedAt: value.archivedAt,
  };
}
function row(
  value: Appointment,
  subject: PrintPatient,
  practitioners: Map<string, string>,
): PrintAppointment {
  const practitionerName = practitioners.get(value.practitionerId);
  if (!practitionerName) throw new Error("PRINT_INCOMPLETE");
  return {
    id: value.id,
    startsAt: value.startsAt,
    endsAt: value.endsAt,
    patientName: subject.fullName,
    phone: subject.phone,
    practitionerName,
    status: value.status,
    reason: value.reason,
  };
}
export class PrintingService {
  private readonly sources: Sources;
  constructor(sources: Sources) {
    this.sources = sources;
  }
  async report(report: ClinicReport): Promise<PrintJob> {
    return {
      clinic: clinic(await this.sources.settings.get()),
      content: { kind: "report", report },
    };
  }
  async schedule(
    date: string,
    practitionerId: string | null,
  ): Promise<PrintJob> {
    const [day] = buildLocalDays(date, date);
    const [all, practitioners, settings] = await Promise.all([
      this.sources.appointments.list(),
      this.sources.practitioners.listIncludingInactive(),
      this.sources.settings.get(),
    ]);
    const appointments = all.filter(
      (a) =>
        a.startsAt >= day.from &&
        a.startsAt < day.to &&
        (!practitionerId || a.practitionerId === practitionerId),
    );
    const names = new Map(practitioners.map((p) => [p.id, p.displayName]));
    const practitionerName = practitionerId ? names.get(practitionerId) : null;
    if (practitionerId && !practitionerName)
      throw new Error("PRINT_INCOMPLETE");
    // Search is capped at 100 and excludes archives. Resolve every referenced ID instead.
    const patients = new Map(
      await Promise.all(
        [...new Set(appointments.map((a) => a.patientId))].map(
          async (id) => [id, await this.sources.patients.findById(id)] as const,
        ),
      ),
    );
    const rows = appointments
      .map((a) => {
        const subject = patients.get(a.patientId);
        if (!subject) throw new Error("PRINT_INCOMPLETE");
        return row(a, subject, names);
      })
      .sort(
        (a, b) =>
          a.startsAt.localeCompare(b.startsAt) || a.id.localeCompare(b.id),
      );
    return {
      clinic: clinic(settings),
      content: {
        kind: "schedule",
        date,
        practitionerName: practitionerName ?? null,
        appointments: rows,
      },
    };
  }
  async patient(id: string): Promise<PrintJob> {
    const [subject, history, practitioners, settings] = await Promise.all([
      this.sources.patients.findById(id),
      this.sources.appointments.listByPatient(id),
      this.sources.practitioners.listIncludingInactive(),
      this.sources.settings.get(),
    ]);
    if (!subject) throw new Error("PRINT_INCOMPLETE");
    const names = new Map(practitioners.map((p) => [p.id, p.displayName]));
    return {
      clinic: clinic(settings),
      content: {
        kind: "patient",
        patient: patient(subject),
        appointments: history
          .map((a) => row(a, subject, names))
          .sort(
            (a, b) =>
              b.startsAt.localeCompare(a.startsAt) || a.id.localeCompare(b.id),
          ),
      },
    };
  }
}
