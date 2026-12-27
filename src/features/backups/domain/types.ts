export type BackupKind = "auto" | "upgrade" | "manual" | "safety" | "other";
export type BackupInfo = { name: string; kind: BackupKind; createdAt: number | null; sizeBytes: number | null };
export type AutoBackupStatus = { lastBackupAt: number | null; failed: boolean; upgradeFailed: boolean; intervalHours: number; keepDays: number };
