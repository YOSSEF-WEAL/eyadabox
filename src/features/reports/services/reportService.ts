import type { ReportRepository } from "../data/reportRepository";
import { buildLocalDays } from "../domain/dateRange";
import type { ClinicReport } from "../domain/types";
export class ReportService {
  private readonly repository: ReportRepository;
  constructor(repository: ReportRepository) {
    this.repository = repository;
  }
  load(
    from: string,
    through: string,
    practitionerId: string | null,
  ): Promise<ClinicReport> {
    return this.repository.load({
      days: buildLocalDays(from, through),
      practitionerId,
    });
  }
}
