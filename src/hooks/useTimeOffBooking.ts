import { useEffect, useState } from "react";
import { timeOffService, type TimeOff } from "@/features/timeOff";
import {
  bookingAcknowledgement,
  needsTimeOffConfirmation,
} from "@/features/timeOff/domain/dates";
import type {
  Appointment,
  SaveAppointmentInput,
} from "@/features/appointments";

export function useTimeOffBooking(
  input: SaveAppointmentInput | null,
  existing: Appointment | null,
  error: string | null,
) {
  const needsCheck = !!input && needsTimeOffConfirmation(input, existing);
  const [revision, setRevision] = useState(0);
  const key = JSON.stringify([
    needsCheck,
    input?.practitionerId,
    input?.startsAt,
    input?.endsAt,
    error,
    revision,
  ]);
  const [result, setResult] = useState<{
    key: string;
    periods: TimeOff[];
    failed: boolean;
  } | null>(null);
  const [accepted, setAccepted] = useState("");
  const practitionerId = input?.practitionerId,
    startsAt = input?.startsAt,
    endsAt = input?.endsAt;
  useEffect(() => {
    if (!needsCheck || !practitionerId || !startsAt || !endsAt) return;
    let active = true;
    timeOffService
      .checkAppointment(practitionerId, startsAt, endsAt)
      .then((periods) => {
        if (active) setResult({ key, periods, failed: false });
      })
      .catch(() => {
        if (active) setResult({ key, periods: [], failed: true });
      });
    return () => {
      active = false;
    };
  }, [needsCheck, practitionerId, startsAt, endsAt, key]);
  const current = result?.key === key ? result : null;
  const receipt =
    input && current && !current.failed
      ? bookingAcknowledgement(input, current.periods)
      : undefined;
  const receiptKey = key + JSON.stringify(receipt);
  const checked = accepted === receiptKey;
  return {
    periods: needsCheck ? (current?.periods ?? []) : [],
    loading: needsCheck && !current,
    failed: needsCheck && !!current?.failed,
    blocked:
      needsCheck &&
      (!current || current.failed || (current.periods.length > 0 && !checked)),
    checked,
    setChecked: (value: boolean) => setAccepted(value ? receiptKey : ""),
    clear: () => setAccepted(""),
    retry: () => {
      setAccepted("");
      setRevision((n) => n + 1);
    },
    acknowledgement: needsCheck && checked ? receipt : undefined,
  };
}
