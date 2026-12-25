import { invokeData } from "@/lib/database/nativeClient";
import type { Appointment, SaveAppointmentInput } from "../domain/types";
import type { AppointmentRepository } from "./appointmentRepository";

export class SqliteAppointmentRepository implements AppointmentRepository {
  list(): Promise<Appointment[]> { return invokeData("appointments_list"); }
  search(query: string): Promise<Appointment[]> { return invokeData("appointments_search", { query }); }
  listByPatient(patientId: string): Promise<Appointment[]> { return invokeData("appointments_by_patient", { patientId }); }
  create(input: SaveAppointmentInput): Promise<Appointment> {
    return invokeData("appointments_save", { appointmentId: null, input });
  }
  update(id: string, input: SaveAppointmentInput): Promise<Appointment> {
    return invokeData("appointments_save", { appointmentId: id, input });
  }
}
