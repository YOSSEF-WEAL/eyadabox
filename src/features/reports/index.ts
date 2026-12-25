import { NativeReportRepository } from "./data/nativeReportRepository";
import { ReportService } from "./services/reportService";
export const reportService = new ReportService(new NativeReportRepository());
export type { ClinicReport, Counts, RangePreset } from "./domain/types";
