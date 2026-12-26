import type { TimeOffRepository } from "../data/timeOffRepository";
import { validatePeriod } from "../domain/dates.ts";
import type {
  PeriodInput,
  ReviewedAppointment,
  TimeOff,
  TimeOffFilter,
} from "../domain/types";
export class TimeOffService {
  private repository: TimeOffRepository;
  constructor(repository: TimeOffRepository) {
    this.repository = repository;
  }
  list(filter: TimeOffFilter = {}) {
    return this.repository.list(filter);
  }
  preview(input: PeriodInput) {
    return this.repository.preview(validatePeriod(input));
  }
  save(
    input: PeriodInput,
    reviewed: ReviewedAppointment[],
    existing?: TimeOff,
  ) {
    return this.repository.save(validatePeriod(input), reviewed, existing);
  }
  delete(record: TimeOff) {
    return this.repository.delete(record);
  }
  checkAppointment(practitionerId: string, startsAt: string, endsAt: string) {
    return this.repository.checkAppointment(practitionerId, startsAt, endsAt);
  }
}
