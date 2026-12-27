import type {
  Appointment,
  AppointmentRange,
  AppointmentRow,
} from "../../appointments/domain/types";
import type { Visit } from "../../visits/types";
import { ageOn, localCivilDate } from "../../clinical/calculations.ts";
import type { Invoice } from "../../billing/domain/types";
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
    range(range: AppointmentRange): Promise<AppointmentRow[]>;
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
  async receipt(invoice: Invoice): Promise<PrintJob> {
    return {
      clinic: clinic(await this.sources.settings.get()),
      content: {
        kind: "receipt",
        // Explicit projection: staff names and the cancellation reason stay internal.
        receipt: {
          number: invoice.number,
          patientName: invoice.patientName,
          practitionerName: invoice.practitionerName,
          issuedAt: invoice.issuedAt,
          cancelled: invoice.status === "void",
          items: invoice.items.map((item) => ({
            description: item.description,
            quantity: item.quantity,
            unitPriceMinor: item.unitPriceMinor,
          })),
          subtotalMinor: invoice.subtotalMinor,
          discountMinor: invoice.discountMinor,
          totalMinor: invoice.totalMinor,
          paidMinor: invoice.paidMinor,
          payments: invoice.payments.map((payment) => ({
            receiptNumber: payment.receiptNumber,
            kind: payment.kind,
            amountMinor: payment.amountMinor,
            method: payment.method,
            paidAt: payment.paidAt,
          })),
        },
      },
    };
  }
  async prescription(visit: Visit, withDiagnosis: boolean): Promise<PrintJob> {
    const [subject, settings] = await Promise.all([
      this.sources.patients.findById(visit.patientId),
      this.sources.settings.get(),
    ]);
    if (!subject) throw new Error("PRINT_INCOMPLETE");
    return {
      clinic: clinic(settings),
      content: {
        kind: "prescription",
        // Explicit projection: internal notes, complaint, author and allergies are never printed.
        prescription: {
          patientName: subject.fullName,
          age: ageOn(subject.dateOfBirth, localCivilDate(visit.visitedAt)),
          practitionerName: visit.practitionerName,
          practitionerSpecialty: visit.practitionerSpecialty,
          visitedAt: visit.visitedAt,
          diagnosis: withDiagnosis ? visit.diagnosis || null : null,
          medicines: visit.medicines.map((item) => ({
            medicine: item.medicine,
            dose: item.dose,
            frequency: item.frequency,
            duration: item.duration,
            instructions: item.instructions,
          })),
          advice: visit.advice,
          followUpOn: visit.followUpOn,
        },
      },
    };
  }
  async schedule(
    date: string,
    practitionerId: string | null,
  ): Promise<PrintJob> {
    const [day] = buildLocalDays(date, date);
    const [appointments, practitioners, settings] = await Promise.all([
      this.sources.appointments.range({
        from: day.from,
        to: day.to,
        practitionerId,
      }),
      this.sources.practitioners.listIncludingInactive(),
      this.sources.settings.get(),
    ]);
    const names = new Map(practitioners.map((p) => [p.id, p.displayName]));
    const practitionerName = practitionerId ? names.get(practitionerId) : null;
    if (practitionerId && !practitionerName)
      throw new Error("PRINT_INCOMPLETE");
    const rows = appointments
      .map((a) => {
        // Explicit projection: even unexpected extra fields cannot reach the print root.
        return {
          id: a.id,
          startsAt: a.startsAt,
          endsAt: a.endsAt,
          patientName: a.patientName,
          phone: a.patientPhone,
          practitionerName: a.practitionerName,
          status: a.status,
          reason: a.reason,
        };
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
