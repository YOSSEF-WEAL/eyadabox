export type AppUpdateProgress = number | null;

export interface AvailableUpdate {
  version: string;
  downloadAndInstall(onProgress: (progress: AppUpdateProgress) => void): Promise<void>;
}
