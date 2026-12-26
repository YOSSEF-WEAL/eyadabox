import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import { NativeTimeOffRepository } from "./data/nativeTimeOffRepository";
import { BrowserTimeOffRepository } from "./data/browserTimeOffRepository";
import { TimeOffService } from "./services/timeOffService";
export const timeOffService = new TimeOffService(
  isTauriRuntime()
    ? new NativeTimeOffRepository()
    : new BrowserTimeOffRepository(),
);
export type {
  TimeOff,
  PeriodInput,
  BookingAcknowledgement,
  AffectedAppointment,
} from "./domain/types";
