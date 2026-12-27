export function localMeasurementTime(value: string): string {
  const date = new Date(value);
  return new Date(date.getTime() - date.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 23);
}
/** Preserve the exact recorded instant when only the values are corrected, including a DST fold. */
export function measurementInstant(local: string, original: string): string {
  return localMeasurementTime(original).slice(0, local.length) === local
    ? original
    : new Date(local).toISOString();
}
