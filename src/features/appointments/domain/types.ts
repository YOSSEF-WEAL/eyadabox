export type AppointmentStatus =
  "scheduled" | "confirmed" | "arrived" | "completed" | "no_show" | "cancelled";

export interface Appointment {
  id: string;
  patientId: string;
  practitionerId: string;
  startsAt: string;
  endsAt: string;
  status: AppointmentStatus;
  reason: string | null;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
  seriesId: string | null;
}

/** Joined screen projection. Notes are fetched only when opening the edit form. */
export interface AppointmentRow extends Omit<Appointment, "notes"> {
  patientName: string;
  patientPhone: string | null;
  patientArchivedAt: string | null;
  practitionerName: string;
  practitionerIsActive: boolean;
}
export interface AppointmentRange {
  from: string;
  to: string;
  practitionerId?: string | null;
}
export interface DashboardAppointments {
  today: AppointmentRow[];
  next: AppointmentRow[];
  registeredPatients: number;
}

export interface PractitionerOption {
  id: string;
  name: string;
  specialty: string;
}

export interface SaveAppointmentInput {
  patientId: string;
  practitionerId: string;
  startsAt: string;
  endsAt: string;
  status: AppointmentStatus;
  reason?: string;
  notes?: string;
}
