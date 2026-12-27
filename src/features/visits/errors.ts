const errors: Record<string, string> = { VISIT_STALE: "stale", VISIT_EXISTS: "exists", VISIT_EMPTY: "empty", VISIT_DOCTOR_REQUIRED: "doctor", VISIT_FOLLOW_UP: "followUp" };
/** Known codes get their own text; anything else already carries a readable message. */
export function visitError(error: unknown, t: (key: string) => string): string {
  const code = error instanceof Error ? error.message : String(error);
  return errors[code] ? t(`clinic.visits.errors.${errors[code]}`) : /^[A-Z_]+$/.test(code) ? t("clinic.dataErrors.unavailable") : code;
}
