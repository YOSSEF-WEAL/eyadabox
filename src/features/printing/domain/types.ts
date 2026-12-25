import type { ClinicReport } from "../../reports/domain/types";

// Explicit print-only shapes. No general or confidential content fields are accepted.
export interface PrintClinic {
  clinicName: string;
  phone: string;
  address: string;
}
export interface PrintPatient {
  id: string;
  fullName: string;
  phone: string | null;
  dateOfBirth: string | null;
  sex: string | null;
  address: string | null;
  archivedAt: string | null;
}
export interface PrintAppointment {
  id: string;
  startsAt: string;
  endsAt: string;
  patientName: string;
  phone: string | null;
  practitionerName: string;
  status: string;
  reason: string | null;
}
export type PrintContent =
  | { kind: "report"; report: ClinicReport }
  | {
      kind: "schedule";
      date: string;
      practitionerName: string | null;
      appointments: PrintAppointment[];
    }
  | {
      kind: "patient";
      patient: PrintPatient;
      appointments: PrintAppointment[];
    };
export interface PrintJob {
  clinic: PrintClinic;
  content: PrintContent;
}
