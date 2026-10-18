import { isTauriRuntime } from "@/lib/runtime/isTauriRuntime";
import { BrowserStaffRepository } from "./data/browserStaffRepository";
import { SqliteStaffRepository } from "./data/sqliteStaffRepository";
import { StaffService } from "./services/staffService";

export const staffService = new StaffService(isTauriRuntime() ? new SqliteStaffRepository() : new BrowserStaffRepository());
export { STAFF_PASSWORD_MAX_LENGTH, STAFF_PASSWORD_MIN_LENGTH } from "./domain/validation";
export type { SaveStaffMemberInput, SaveStaffMemberOptions, StaffMember, StaffRole } from "./domain/types";
