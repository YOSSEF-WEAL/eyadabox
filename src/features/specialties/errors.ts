const keys: Record<string, string> = {
  SPECIALTY_INVALID: "clinic.specialties.ui.invalid",
  SPECIALTY_STALE: "clinic.specialties.ui.stale",
};
export function specialtyError(error: unknown, t: (key: string) => string): string {
  const code = error instanceof Error ? error.message : String(error);
  const key = keys[code];
  return key ? t(key) : t("clinic.specialties.ui.unavailable");
}
