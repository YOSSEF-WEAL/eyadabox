import { BrowserAppointmentRepository } from "./data/browserAppointmentRepository";
import { SqliteAppointmentRepository } from "./data/sqliteAppointmentRepository";
import { AppointmentService } from "./services/appointmentService";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import { patientService } from "@/features/patients";
import { practitionerService } from "@/features/practitioners";
import { timeOffService } from "@/features/timeOff";

export const appointmentService = new AppointmentService(
  isTauriRuntime()
    ? new SqliteAppointmentRepository()
    : new BrowserAppointmentRepository(),
  patientService,
  practitionerService,
  timeOffService,
);
export { OUTSIDE_WORKING_HOURS_CODE } from "./services/appointmentService";
export { TIME_OFF_CODE } from "./services/appointmentService";
export type { AppointmentSaveOptions } from "./services/appointmentService";
export { evaluateAppointmentWorkingHours } from "./domain/workingHours";
export type {
  WorkingHoursEvaluation,
  WorkingInterval,
} from "./domain/workingHours";
export type {
  Appointment,
  AppointmentRow,
  AppointmentRange,
  DashboardAppointments,
  AppointmentStatus,
  PractitionerOption,
  SaveAppointmentInput,
} from "./domain/types";
