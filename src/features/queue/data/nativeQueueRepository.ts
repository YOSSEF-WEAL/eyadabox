import { invokeData } from "@/lib/database/nativeClient";
import type { QueueRow, QueueActionInput } from "../domain/types";
import type { QueueRepository } from "./queueRepository";
export class NativeQueueRepository implements QueueRepository {
  load(
    from: string,
    to: string,
    practitionerId: string | null,
  ): Promise<QueueRow[]> {
    return invokeData("queue_load", { from, to, practitionerId });
  }
  act(input: QueueActionInput): Promise<void> {
    return invokeData("queue_act", { input });
  }
}
