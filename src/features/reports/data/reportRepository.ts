import type { ClinicReport, ReportInput } from "../domain/types";
export interface ReportRepository {
  load(input: ReportInput): Promise<ClinicReport>;
}
