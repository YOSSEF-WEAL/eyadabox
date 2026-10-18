import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import type { DangerAction, ExportKind, LocalBackup } from "../domain/types";

function nativeOnly() {
  if (!isTauriRuntime()) throw new Error("DANGER_ZONE_NATIVE_RUNTIME_REQUIRED");
}

export const dangerZoneService = {
  async listBackups(): Promise<LocalBackup[]> {
    nativeOnly();
    return invoke<LocalBackup[]>("list_local_backups");
  },
  async deleteBackup(backupName: string): Promise<void> {
    nativeOnly();
    return invoke("delete_local_backup", { backupName, confirmation: "DELETE" });
  },
  async runAction(action: DangerAction): Promise<string> {
    nativeOnly();
    return invoke<string>("danger_zone_action", { action, confirmation: "DELETE" });
  },
  async exportData(kind: ExportKind): Promise<string> {
    nativeOnly();
    return invoke<string>("export_clinic_data", { kind });
  },
};
