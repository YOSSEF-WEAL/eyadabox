import { invokeData } from "@/lib/database/nativeClient";
import type { ClinicReport, ReportInput } from "../domain/types";
import type { ReportRepository } from "./reportRepository";
export class NativeReportRepository implements ReportRepository {
  load(input: ReportInput): Promise<ClinicReport> {
    return invokeData("reports_load", { input });
  }
}
