import { invokeData as invokeNative } from "@/lib/database/nativeClient";
import { toDatabaseError } from "@/lib/database/errors";
import type { SaveStaffMemberInput, StaffMember, StaffRole } from "../domain/types";
import type { StaffRepository } from "./staffRepository";

/** Shape returned by the native `admin_create_staff` / `admin_update_staff` commands. */
type SafeStaff = {
  id: string;
  displayName: string;
  username: string;
  role: "admin" | "doctor" | "receptionist";
  isActive: boolean;
  hasCredentials: boolean;
  createdAt: string;
  updatedAt: string;
};

function toStaffRole(role: "admin" | "doctor" | "receptionist"): StaffRole {
  return role === "doctor" ? "practitioner" : role;
}

function toDatabaseRole(role: StaffRole): "admin" | "doctor" | "receptionist" {
  return role === "practitioner" ? "doctor" : role;
}

/** Maps a native `SafeStaff` directly, so a committed write is never misreported by a re-read. */
function mapSafeStaff(staff: SafeStaff): StaffMember {
  return { id: staff.id, displayName: staff.displayName, username: staff.username, role: toStaffRole(staff.role), isActive: staff.isActive, hasCredentials: staff.hasCredentials, createdAt: staff.createdAt, updatedAt: staff.updatedAt };
}

export class SqliteStaffRepository implements StaffRepository {
  async list(): Promise<StaffMember[]> {
    return (await invokeNative<SafeStaff[]>("staff_list")).map(mapSafeStaff);
  }

  async findById(id: string): Promise<StaffMember | null> {
    const row = await invokeNative<SafeStaff | null>("staff_find", { staffUserId: id });
    return row ? mapSafeStaff(row) : null;
  }

  async create(input: SaveStaffMemberInput, password: string | null = null): Promise<StaffMember> {
    try {
      // One native transaction: validation, username uniqueness, insert, and
      // password hashing. It cannot partially succeed.
      const staff = await invokeNative<SafeStaff>("admin_create_staff", {
        displayName: input.displayName,
        username: input.username,
        role: toDatabaseRole(input.role),
        isActive: input.isActive,
        password,
      });
      // The native command returns the committed row (with a boolean `hasCredentials`), so no
      // re-read is needed after the transaction commits.
      return mapSafeStaff(staff);
    } catch (error) {
      throw toDatabaseError(error, "Unable to create the staff member.");
    }
  }

  async update(id: string, input: SaveStaffMemberInput): Promise<StaffMember> {
    try {
      // One native transaction: profile + role + active state together, with the
      // last-active-credentialed-admin guard. It cannot partially succeed.
      const staff = await invokeNative<SafeStaff>("admin_update_staff", {
        staffUserId: id,
        displayName: input.displayName,
        username: input.username,
        role: toDatabaseRole(input.role),
        isActive: input.isActive,
      });
      // The native command returns the committed row (with a boolean `hasCredentials`), so no
      // re-read is needed after the transaction commits.
      return mapSafeStaff(staff);
    } catch (error) {
      throw toDatabaseError(error, "Unable to update the staff member.");
    }
  }

  async createCredentials(id: string, password: string): Promise<void> {
    await invokeNative("admin_create_staff_credentials", { staffUserId: id, password });
  }

  async resetPassword(id: string, password: string): Promise<void> {
    await invokeNative("admin_reset_staff_password", { staffUserId: id, password });
  }
}
