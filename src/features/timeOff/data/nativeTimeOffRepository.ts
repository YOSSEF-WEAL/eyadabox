import { invokeData } from "@/lib/database/nativeClient";
import type { TimeOffRepository } from "./timeOffRepository";
import type {
  AffectedAppointment,
  PeriodInput,
  ReviewedAppointment,
  TimeOff,
  TimeOffFilter,
} from "../domain/types";
export class NativeTimeOffRepository implements TimeOffRepository {
  list({ practitionerId, from, through }: TimeOffFilter): Promise<TimeOff[]> {
    return invokeData("time_off_list", {
      practitionerId: practitionerId ?? null,
      from: from ?? null,
      through: through ?? null,
    });
  }
  preview(input: PeriodInput): Promise<AffectedAppointment[]> {
    return invokeData("time_off_preview", { input });
  }
  save(
    input: PeriodInput,
    reviewed: ReviewedAppointment[],
    existing?: TimeOff,
  ): Promise<TimeOff> {
    return invokeData("time_off_save", {
      input,
      reviewed,
      id: existing?.id ?? null,
      expectedRevision: existing?.revision ?? null,
    });
  }
  delete({ id, revision }: TimeOff): Promise<void> {
    return invokeData("time_off_delete", { id, revision });
  }
  checkAppointment(
    practitionerId: string,
    startsAt: string,
    endsAt: string,
  ): Promise<TimeOff[]> {
    return invokeData("time_off_check_appointment", {
      practitionerId,
      startsAt,
      endsAt,
    });
  }
}
