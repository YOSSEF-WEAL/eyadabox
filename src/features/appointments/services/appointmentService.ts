import type { AppointmentRepository } from "../data/appointmentRepository";
import type {
  Appointment,
  AppointmentRange,
  AppointmentRow,
  DashboardAppointments,
  SaveAppointmentInput,
} from "../domain/types";
import { validateAppointmentInput } from "../domain/validation.ts";
import {
  matchesAcknowledgement,
  needsTimeOffConfirmation,
} from "../../timeOff/domain/dates.ts";
import type {
  BookingAcknowledgement,
  TimeOff,
} from "../../timeOff/domain/types";
import {
  evaluateAppointmentWorkingHours,
  type WorkingInterval,
} from "../domain/workingHours.ts";

interface PatientAppointmentEligibility {
  findById(id: string): Promise<{ archivedAt: string | null } | null>;
}

export interface PractitionerAppointmentSchedule {
  findById(id: string): Promise<{ workingHours: WorkingInterval[] } | null>;
}

export const OUTSIDE_WORKING_HOURS_CODE = "APPOINTMENT_OUTSIDE_WORKING_HOURS";
export const TIME_OFF_CODE = "APPOINTMENT_TIME_OFF";

export interface AppointmentSaveOptions {
  /**
   * Explicit user acknowledgement that the appointment is outside the
   * practitioner's configured working hours. Without it the service rejects the
   * change; cancelled appointments are exempt because they do not occupy time.
   */
  acknowledgeOutsideWorkingHours?: boolean;
  timeOffAcknowledgement?: BookingAcknowledgement;
}

export class AppointmentService {
  private readonly repository: AppointmentRepository;
  private readonly patientLookup: PatientAppointmentEligibility;
  private readonly practitionerLookup: PractitionerAppointmentSchedule;
  private readonly timeOffLookup: {
    checkAppointment(
      practitionerId: string,
      startsAt: string,
      endsAt: string,
    ): Promise<TimeOff[]>;
  };

  constructor(
    repository: AppointmentRepository,
    patientLookup: PatientAppointmentEligibility,
    practitionerLookup: PractitionerAppointmentSchedule,
    timeOffLookup: AppointmentService["timeOffLookup"],
  ) {
    this.repository = repository;
    this.patientLookup = patientLookup;
    this.practitionerLookup = practitionerLookup;
    this.timeOffLookup = timeOffLookup;
  }
  range(range: AppointmentRange): Promise<AppointmentRow[]> {
    return this.repository.range(range);
  }
  dashboard(range: AppointmentRange): Promise<DashboardAppointments> {
    return this.repository.dashboard(range);
  }
  notifications(through: string): Promise<AppointmentRow[]> {
    return this.repository.notifications(through);
  }
  findById(id: string): Promise<Appointment | null> {
    return this.repository.findById(id);
  }
  search(query: string): Promise<Appointment[]> {
    return this.repository.search(query);
  }
  listByPatient(patientId: string): Promise<Appointment[]> {
    return this.repository.listByPatient(patientId);
  }

  async create(
    input: SaveAppointmentInput,
    options: AppointmentSaveOptions = {},
  ): Promise<Appointment> {
    const validInput = validateAppointmentInput(input);
    const patient = await this.patientLookup.findById(validInput.patientId);
    if (!patient || patient.archivedAt) throw new Error("PATIENT_ARCHIVED");
    await this.assertWithinWorkingHours(validInput, options);
    await this.assertTimeOff(validInput, options);
    return this.repository.create(validInput, options.timeOffAcknowledgement);
  }

  async update(
    id: string,
    input: SaveAppointmentInput,
    options: AppointmentSaveOptions = {},
  ): Promise<Appointment> {
    const validInput = validateAppointmentInput(input);
    await this.assertWithinWorkingHours(validInput, options);
    await this.assertTimeOff(
      validInput,
      options,
      await this.repository.findById(id),
    );
    return this.repository.update(
      id,
      validInput,
      options.timeOffAcknowledgement,
    );
  }

  private async assertTimeOff(
    input: SaveAppointmentInput,
    options: AppointmentSaveOptions,
    existing?: Appointment | null,
  ) {
    if (!needsTimeOffConfirmation(input, existing)) return;
    const periods = await this.timeOffLookup.checkAppointment(
      input.practitionerId,
      input.startsAt,
      input.endsAt,
    );
    if (!matchesAcknowledgement(input, periods, options.timeOffAcknowledgement))
      throw new Error(TIME_OFF_CODE);
  }

  /** True when the supplied times fall outside the practitioner's configured hours. */
  async isOutsideWorkingHours(
    input: Pick<SaveAppointmentInput, "practitionerId" | "startsAt" | "endsAt">,
  ): Promise<boolean> {
    if (!input.practitionerId) return false;
    const practitioner = await this.practitionerLookup.findById(
      input.practitionerId,
    );
    if (!practitioner) return false;
    return !evaluateAppointmentWorkingHours(
      input.startsAt,
      input.endsAt,
      practitioner.workingHours,
    ).inside;
  }

  private async assertWithinWorkingHours(
    input: SaveAppointmentInput,
    options: AppointmentSaveOptions,
  ): Promise<void> {
    if (options.acknowledgeOutsideWorkingHours) return;
    if (input.status === "cancelled") return;
    const practitioner = await this.practitionerLookup.findById(
      input.practitionerId,
    );
    if (!practitioner) return;
    if (
      !evaluateAppointmentWorkingHours(
        input.startsAt,
        input.endsAt,
        practitioner.workingHours,
      ).inside
    ) {
      throw new Error(OUTSIDE_WORKING_HOURS_CODE);
    }
  }
}
