import { invokeData } from "@/lib/database/nativeClient";
import type {
  Appointment,
  AppointmentRange,
  AppointmentRow,
  DashboardAppointments,
  SaveAppointmentInput,
} from "../domain/types";
import type { AppointmentRepository } from "./appointmentRepository";

export class SqliteAppointmentRepository implements AppointmentRepository {
  range(range: AppointmentRange): Promise<AppointmentRow[]> {
    return invokeData("appointments_range", {
      ...range,
      practitionerId: range.practitionerId ?? null,
    });
  }
  dashboard({ from, to }: AppointmentRange): Promise<DashboardAppointments> {
    return invokeData("appointments_dashboard", { from, to });
  }
  notifications(through: string): Promise<AppointmentRow[]> {
    return invokeData("appointments_notifications", { through });
  }
  findById(id: string): Promise<Appointment | null> {
    return invokeData("appointments_find", { id });
  }
  search(query: string): Promise<Appointment[]> {
    return invokeData("appointments_search", { query });
  }
  listByPatient(patientId: string): Promise<Appointment[]> {
    return invokeData("appointments_by_patient", { patientId });
  }
  create(input: SaveAppointmentInput): Promise<Appointment> {
    return invokeData("appointments_save", { appointmentId: null, input });
  }
  update(id: string, input: SaveAppointmentInput): Promise<Appointment> {
    return invokeData("appointments_save", { appointmentId: id, input });
  }
}
