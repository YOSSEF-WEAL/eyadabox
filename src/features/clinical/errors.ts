const errors: Record<string, string> = {
  CLINICAL_INVALID: "invalid", CLINICAL_STALE: "stale", CLINICAL_FORM_INACTIVE: "inactive", CLINICAL_COURSE_CLOSED: "closed", CLINICAL_COURSE_HAS_ENTRIES: "hasEntries", CLINICAL_CONFIRMATION: "confirmation",
  MEDICAL_INVALID: "measurement", MEDICAL_STALE: "stale", DATA_FORBIDDEN: "forbidden", DATA_UNAUTHENTICATED: "forbidden",
};
export function clinicalError(error: unknown, t: (key: string) => string): string {
  const code = error instanceof Error ? error.message : String(error);
  return t(`clinic.clinical.errors.${errors[code] ?? "unavailable"}`);
}
