const keys: Record<string, string> = {
  TIME_OFF_OVERLAP: "overlap",
  TIME_OFF_STALE: "stale",
  TIME_OFF_PREVIEW_STALE: "previewStale",
  DATA_INVALID: "invalid",
};
export function timeOffErrorKey(error: unknown): string {
  const code = error instanceof Error ? error.message : String(error);
  return `clinic.timeOff.errors.${keys[code] ?? "unavailable"}`;
}
