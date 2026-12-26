export interface TimeOff {
  id: string;
  practitionerId: string;
  practitionerName: string;
  firstDate: string;
  lastDate: string;
  reason: string | null;
  revision: number;
}
export interface PeriodInput {
  practitionerId: string;
  firstDate: string;
  lastDate: string;
  reason?: string;
}
export interface AffectedAppointment {
  id: string;
  patientName: string;
  startsAt: string;
  endsAt: string;
  status: string;
  updatedAt: string;
}
export type ReviewedAppointment = AffectedAppointment;
export interface BookingAcknowledgement {
  practitionerId: string;
  startsAt: string;
  endsAt: string;
  periods: { id: string; revision: number }[];
}
export interface TimeOffFilter {
  practitionerId?: string | null;
  from?: string;
  through?: string;
}
