import type { BackupInfo } from "./types";

export function backupTime(milliseconds: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(milliseconds));
}
/** Type, date and size; a file whose name holds no time keeps its name so it stays identifiable. */
export function backupLabel(backup: BackupInfo, t: (key: string, values?: Record<string, string>) => string, language: string): string {
  const locale = language === "ar" ? "ar-EG" : "en-GB";
  const when = backup.createdAt === null ? backup.name : backupTime(backup.createdAt, locale);
  const size = backup.sizeBytes === null ? "" : ` — ${t("clinic.backups.size", { size: new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(backup.sizeBytes / 1_000_000) })}`;
  return `${t(`clinic.backups.kinds.${backup.kind}`)} — ${when}${size}`;
}
