import { NativeSeriesRepository } from "./data/nativeSeriesRepository";
import { SeriesService } from "./services/seriesService";
export const seriesService = new SeriesService(new NativeSeriesRepository());
export type {
  SeriesVisit,
  SeriesReview,
  SeriesSaved,
  Recurrence,
  DraftVisit,
} from "./domain/types";
