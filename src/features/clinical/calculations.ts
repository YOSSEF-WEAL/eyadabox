const DAY = 86_400_000;
export function isEyePair(key: string) { return /(?:Right|Left)$/.test(key); }
export function civilDate(value: string): Date | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return null;
  const [year, month, day] = value.split("-").map(Number);
  const date = new Date(0); date.setUTCHours(0, 0, 0, 0); date.setUTCFullYear(year, month - 1, day);
  return year >= 1 && year <= 9999 && date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day ? date : null;
}
export function localCivilDate(instant: string): string {
  const d = new Date(instant);
  return `${String(d.getFullYear()).padStart(4, "0")}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}
export interface PregnancyCalculation { edd: string | null; basis: "lmp" | "entered"; referenceDate: string; weeks: number | null; days: number | null }
export function pregnancyCalculation(values: Record<string, unknown>, asOf: string, closed = false): PregnancyCalculation {
  const entered = typeof values.eddOverride === "string" && !!values.eddOverride;
  const referenceDate = closed ? typeof values.outcomeDate === "string" ? values.outcomeDate : "" : asOf;
  const result: PregnancyCalculation = { edd: null, basis: entered ? "entered" : "lmp", referenceDate, weeks: null, days: null };
  const lmp = typeof values.lmpDate === "string" ? civilDate(values.lmpDate) : null;
  const cycle = values.cycleDays ?? 28;
  if (typeof cycle !== "number" || !Number.isInteger(cycle) || cycle < 20 || cycle > 45 || (values.lmpDate && !lmp)) return result;
  const edd = entered ? civilDate(String(values.eddOverride)) : lmp ? new Date(lmp.getTime() + (280 + cycle - 28) * DAY) : null;
  if (!edd || edd.getUTCFullYear() < 1 || edd.getUTCFullYear() > 9999) return result;
  result.edd = edd.toISOString().slice(0, 10);
  const date = civilDate(referenceDate);
  if (!date || (lmp && date < lmp)) return result;
  const elapsed = Math.floor((date.getTime() - (edd.getTime() - 280 * DAY)) / DAY);
  if (elapsed < 0 || elapsed > 45 * 7) return result;
  return { ...result, weeks: Math.floor(elapsed / 7), days: elapsed % 7 };
}
function clamped(year: number, month: number, day: number): Date {
  const date = new Date(0); date.setUTCHours(0, 0, 0, 0); date.setUTCFullYear(year, month + 1, 0);
  date.setUTCDate(Math.min(day, date.getUTCDate())); return date;
}
export function ageOn(birthDate: string | null | undefined, onDate: string): { years: number; months: number; days: number } | null {
  const birth = birthDate ? civilDate(birthDate) : null, date = civilDate(onDate);
  if (!birth || !date || date < birth) return null;
  let years = date.getUTCFullYear() - birth.getUTCFullYear();
  let anniversary = clamped(birth.getUTCFullYear() + years, birth.getUTCMonth(), birth.getUTCDate());
  if (anniversary > date) { years--; anniversary = clamped(birth.getUTCFullYear() + years, birth.getUTCMonth(), birth.getUTCDate()); }
  let months = (date.getUTCFullYear() - anniversary.getUTCFullYear()) * 12 + date.getUTCMonth() - anniversary.getUTCMonth();
  let month = clamped(anniversary.getUTCFullYear(), anniversary.getUTCMonth() + months, anniversary.getUTCDate());
  if (month > date) { months--; month = clamped(anniversary.getUTCFullYear(), anniversary.getUTCMonth() + months, anniversary.getUTCDate()); }
  return { years, months, days: Math.round((date.getTime() - month.getTime()) / DAY) };
}
export function signedDioptre(value: number): string { return new Intl.NumberFormat("en-GB", { signDisplay: "always", minimumFractionDigits: 2, maximumFractionDigits: 6 }).format(value); }
