import { invokeData } from "@/lib/database/nativeClient";
import type { ClinicSettings, SaveClinicSettingsInput } from "../domain/types";
import type { ClinicSettingsRepository } from "./clinicSettingsRepository";

export class SqliteClinicSettingsRepository implements ClinicSettingsRepository {
  get(): Promise<ClinicSettings> { return invokeData("settings_get"); }
  save(input: SaveClinicSettingsInput): Promise<ClinicSettings> { return invokeData("settings_save", { input }); }
}
