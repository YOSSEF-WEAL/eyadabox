import { invoke } from "@tauri-apps/api/core";
import { shouldSeedDemoData } from "./seedDemoData";

let databasePromise: Promise<void> | undefined;

export function getDatabase(): Promise<void> {
  databasePromise ??= invoke<void>("initialize_database", {
    seedDemo: shouldSeedDemoData(import.meta.env),
  });
  return databasePromise;
}

export function resetDatabaseConnection(): void {
  databasePromise = undefined;
}
