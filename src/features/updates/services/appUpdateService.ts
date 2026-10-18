import { check, type Update } from "@tauri-apps/plugin-updater";
import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import type { AvailableUpdate } from "../domain/types";

function toAvailableUpdate(update: Update): AvailableUpdate {
  return {
    version: update.version,
    downloadAndInstall: (onProgress) => {
      let total = 0;
      let downloaded = 0;
      return update.downloadAndInstall(
        (event) => {
          if (event.event === "Started") total = event.data.contentLength ?? 0;
          if (event.event === "Progress") {
            downloaded += event.data.chunkLength;
            onProgress(total ? Math.round((downloaded / total) * 100) : null);
          }
        },
        { restartAfterInstall: true },
      );
    },
  };
}

export const appUpdateService = {
  isSupported: isTauriRuntime,
  async checkForUpdate(): Promise<AvailableUpdate | null> {
    if (!isTauriRuntime()) return null;
    const update = await check({ timeout: 30_000 });
    return update ? toAvailableUpdate(update) : null;
  },
};
