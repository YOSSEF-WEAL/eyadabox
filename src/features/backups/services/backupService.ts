import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import type { AutoBackupStatus, BackupInfo } from "../domain/types";

const RESTORE_CONFIRMATION = "DELETE";

function nativeOnly() {
  if (!isTauriRuntime()) throw new Error("BACKUP_NATIVE_RUNTIME_REQUIRED");
}

/**
 * Typed boundary for the native local-backup commands. Dialogs, filesystem access, validation and
 * authorization stay in Rust; this only forwards the validated backup name and returns typed results.
 */
export const backupService = {
  /** Lists the app-managed local backups, newest first (as ordered by the native command). */
  async listBackups(): Promise<BackupInfo[]> {
    nativeOnly();
    return invoke<BackupInfo[]>("list_local_backups");
  },
  /** Time and outcome of the automatic copies; administrators only. */
  async autoStatus(): Promise<AutoBackupStatus> {
    nativeOnly();
    return invoke<AutoBackupStatus>("auto_backup_status");
  },
  /** Creates a timestamped managed backup of the live database. */
  async createBackup(): Promise<BackupInfo> {
    nativeOnly();
    return invoke<BackupInfo>("create_local_backup");
  },
  /** Schedules a restore of a managed backup; the live database is replaced and the app restarts. */
  async scheduleRestore(backupName: string): Promise<void> {
    nativeOnly();
    await invoke("schedule_local_restore", { backupName, confirmation: RESTORE_CONFIRMATION });
  },
  /** Opens a native save dialog; resolves to the chosen file name, or `null` when cancelled. */
  async exportBackup(backupName: string): Promise<string | null> {
    nativeOnly();
    return invoke<string | null>("export_local_backup", { backupName });
  },
  /** Opens a native open dialog; resolves to the new managed backup, or `null` when cancelled. */
  async importBackup(): Promise<BackupInfo | null> {
    nativeOnly();
    return invoke<BackupInfo | null>("import_local_backup");
  },
};
