import type {
  AffectedAppointment,
  PeriodInput,
  ReviewedAppointment,
  TimeOff,
  TimeOffFilter,
} from "../domain/types";
export interface TimeOffRepository {
  list(filter: TimeOffFilter): Promise<TimeOff[]>;
  preview(input: PeriodInput): Promise<AffectedAppointment[]>;
  save(
    input: PeriodInput,
    reviewed: ReviewedAppointment[],
    existing?: TimeOff,
  ): Promise<TimeOff>;
  delete(record: TimeOff): Promise<void>;
  checkAppointment(
    practitionerId: string,
    startsAt: string,
    endsAt: string,
  ): Promise<TimeOff[]>;
}
