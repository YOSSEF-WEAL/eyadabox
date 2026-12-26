import { invokeData } from "@/lib/database/nativeClient";
import type {
  SeriesRepository,
  SeriesVisit,
  SeriesReview,
  SeriesSaved,
} from "../domain/types";
import type { SaveAppointmentInput } from "../../appointments/domain/types";
export class NativeSeriesRepository implements SeriesRepository {
  preview(
    base: SaveAppointmentInput,
    visits: SeriesVisit[],
  ): Promise<SeriesReview[]> {
    return invokeData("series_preview", { base, visits });
  }
  save(
    base: SaveAppointmentInput,
    visits: SeriesVisit[],
  ): Promise<SeriesSaved> {
    return invokeData("series_save", { base, visits });
  }
  cancel(
    appointmentId: string,
    expectedUpdatedAt: string,
    expectedStatus: string,
    scope: "this" | "later",
  ): Promise<number> {
    return invokeData("series_cancel", {
      appointmentId,
      expectedUpdatedAt,
      expectedStatus,
      scope,
    });
  }
}
