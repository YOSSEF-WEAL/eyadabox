import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import { NativeQueueRepository } from "./data/nativeQueueRepository";
import { BrowserQueueRepository } from "./data/browserQueueRepository";
import { QueueService } from "./services/queueService";
export const queueService = new QueueService(
  isTauriRuntime() ? new NativeQueueRepository() : new BrowserQueueRepository(),
);
export type { QueueRow, QueueAction, QueueActionInput } from "./domain/types";
