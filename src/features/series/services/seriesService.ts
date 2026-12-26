import type { SeriesRepository, SeriesVisit } from "../domain/types";
import type { SaveAppointmentInput } from "../../appointments/domain/types";
import { validateAppointmentInput } from "../../appointments/domain/validation.ts";
function baseInput(base: SaveAppointmentInput): SaveAppointmentInput {
  const v = validateAppointmentInput(base);
  return {
    patientId: v.patientId,
    practitionerId: v.practitionerId,
    startsAt: v.startsAt,
    endsAt: v.endsAt,
    status: v.status,
    reason: v.reason,
    notes: v.notes,
  };
}
export class SeriesService {
  private repository: SeriesRepository;
  constructor(repository: SeriesRepository) {
    this.repository = repository;
  }
  preview(base: SaveAppointmentInput, visits: SeriesVisit[]) {
    return this.repository.preview(baseInput(base), visits);
  }
  save(base: SaveAppointmentInput, visits: SeriesVisit[]) {
    return this.repository.save(baseInput(base), visits);
  }
  cancel(
    appointmentId: string,
    expectedUpdatedAt: string,
    expectedStatus: string,
    scope: "this" | "later",
  ) {
    return this.repository.cancel(
      appointmentId,
      expectedUpdatedAt,
      expectedStatus,
      scope,
    );
  }
}
