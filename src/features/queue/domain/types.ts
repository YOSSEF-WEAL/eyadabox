export interface QueueRow {
  appointmentId: string;
  patientId: string;
  patientName: string;
  practitionerId: string;
  practitionerName: string;
  startsAt: string;
  status: string;
  updatedAt: string;
  arrivedAt: string | null;
  calledAt: string | null;
  position: number | null;
  revision: number | null;
}
export type QueueAction =
  "arrive" | "call" | "return" | "complete" | "no_show" | "up" | "down";
export interface QueueActionInput {
  appointmentId: string;
  expectedStatus: string;
  expectedUpdatedAt: string;
  expectedRevision: number | null;
  action: QueueAction;
  practitionerId: string | null;
  neighbor: { appointmentId: string; revision: number } | null;
}
