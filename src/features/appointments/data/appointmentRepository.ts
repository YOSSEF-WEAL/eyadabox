import type {
  Appointment,
  AppointmentRange,
  AppointmentRow,
  DashboardAppointments,
  SaveAppointmentInput,
} from "../domain/types";
import type { BookingAcknowledgement } from "../../timeOff/domain/types";

export interface AppointmentRepository {
  range(range: AppointmentRange): Promise<AppointmentRow[]>;
  dashboard(range: AppointmentRange): Promise<DashboardAppointments>;
  notifications(through: string): Promise<AppointmentRow[]>;
  findById(id: string): Promise<Appointment | null>;
  search(query: string): Promise<Appointment[]>;
  listByPatient(patientId: string): Promise<Appointment[]>;
  create(
    input: SaveAppointmentInput,
    acknowledgement?: BookingAcknowledgement,
  ): Promise<Appointment>;
  update(
    id: string,
    input: SaveAppointmentInput,
    acknowledgement?: BookingAcknowledgement,
  ): Promise<Appointment>;
}
