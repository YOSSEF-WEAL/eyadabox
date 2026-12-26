import type { QueueRow, QueueActionInput } from "../domain/types";
export interface QueueRepository {
  load(
    from: string,
    to: string,
    practitionerId: string | null,
  ): Promise<QueueRow[]>;
  act(input: QueueActionInput): Promise<void>;
}
