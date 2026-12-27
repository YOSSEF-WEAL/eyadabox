export type DangerAction = "appointments" | "patients" | "practitioners" | "operational" | "factory_reset";

export type ExportKind = "patients" | "appointments";

export type { BackupInfo as LocalBackup } from "@/features/backups";
