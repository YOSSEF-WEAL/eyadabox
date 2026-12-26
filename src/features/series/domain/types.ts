import type { SaveAppointmentInput } from "../../appointments/domain/types";
import type {
  BookingAcknowledgement,
  TimeOff,
} from "../../timeOff/domain/types";
export interface Recurrence {
  unit: "days" | "weeks" | "months";
  interval: number;
  count: number;
}
export interface DraftVisit {
  key: number;
  localStart: string;
  include: boolean;
}
export interface SeriesVisit {
  startsAt: string;
  endsAt: string;
  timeOffAcknowledgement?: BookingAcknowledgement;
  acknowledgeOutsideWorkingHours?: boolean;
}
export interface SeriesReview {
  index: number;
  startsAt: string;
  endsAt: string;
  conflict: boolean;
  outsideWorkingHours: boolean;
  clockChange: boolean;
  timeOff: TimeOff[];
  error: string | null;
}
export interface SeriesSaved {
  seriesId: string | null;
  appointmentIds: string[];
  failures: { index: number; code: string }[];
}
export interface SeriesRepository {
  preview(
    base: SaveAppointmentInput,
    visits: SeriesVisit[],
  ): Promise<SeriesReview[]>;
  save(base: SaveAppointmentInput, visits: SeriesVisit[]): Promise<SeriesSaved>;
  cancel(
    appointmentId: string,
    expectedUpdatedAt: string,
    expectedStatus: string,
    scope: "this" | "later",
  ): Promise<number>;
}
