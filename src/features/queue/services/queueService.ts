import type { QueueRepository } from "../data/queueRepository";
import type { QueueActionInput } from "../domain/types";
import { todayRange } from "../../appointments/domain/periods.ts";
export class QueueService {
  private repository: QueueRepository;
  constructor(repository: QueueRepository) {
    this.repository = repository;
  }
  today(practitionerId: string | null, now = new Date()) {
    const { from, to } = todayRange(now);
    return this.repository.load(from, to, practitionerId);
  }
  act(input: QueueActionInput) {
    return this.repository.act(input);
  }
}
