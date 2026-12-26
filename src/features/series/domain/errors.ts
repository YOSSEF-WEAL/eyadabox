export function seriesErrorKey(code: string): string {
  const keys: Record<string, string> = {
    APPOINTMENT_CONFLICT: "conflict",
    APPOINTMENT_TIME_OFF: "timeOff",
    APPOINTMENT_OUTSIDE_WORKING_HOURS: "outside",
    SERIES_DURATION_MISMATCH: "duration",
    DATA_INVALID: "invalid",
    PATIENT_OR_PRACTITIONER_UNAVAILABLE: "unavailable",
    SERIES_LOCAL_TIME_INVALID: "clock",
    SERIES_RULE_INVALID: "rule",
    SERIES_STALE: "stale",
    SERIES_PROTECTED_VISIT: "protected",
  };
  return `clinic.series.errors.${keys[code] ?? "failed"}`;
}
