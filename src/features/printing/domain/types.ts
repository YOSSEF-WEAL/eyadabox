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
export interface PrintReceipt {
  number: number;
  patientName: string;
  practitionerName: string | null;
  issuedAt: string;
  cancelled: boolean;
  items: { description: string; quantity: number; unitPriceMinor: number }[];
  subtotalMinor: number;
  discountMinor: number;
  totalMinor: number;
  paidMinor: number;
  payments: {
    receiptNumber: number;
    kind: "payment" | "refund";
    amountMinor: number;
    method: string;
    paidAt: string;
  }[];
}
export interface PrintPrescription {
  patientName: string;
  age: { years: number; months: number; days: number } | null;
  practitionerName: string;
  practitionerSpecialty: string | null;
  visitedAt: string;
  diagnosis: string | null;
  medicines: {
    medicine: string;
    dose: string;
    frequency: string;
    duration: string;
    instructions: string;
  }[];
  advice: string;
  followUpOn: string | null;
}
export type PrintContent =
  | { kind: "prescription"; prescription: PrintPrescription }
  | { kind: "receipt"; receipt: PrintReceipt }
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
