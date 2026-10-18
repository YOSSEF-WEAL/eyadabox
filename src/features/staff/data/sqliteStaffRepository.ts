import { invoke } from "@tauri-apps/api/core";
import { getDatabase } from "@/lib/database/client";
import { DatabaseError, toDatabaseError } from "@/lib/database/errors";
import type { SaveStaffMemberInput, StaffMember, StaffRole } from "../domain/types";
import type { StaffRepository } from "./staffRepository";

type StaffRow = {
  id: string;
  display_name: string;
  username: string;
  role: "admin" | "doctor" | "receptionist";
  is_active: number;
  has_credentials: number;
  created_at: string;
  updated_at: string;
};

/** Shape returned by the native `admin_create_staff` / `admin_update_staff` commands. */
type SafeStaff = {
  id: string;
  displayName: string;
  username: string;
  role: StaffRow["role"];
  isActive: boolean;
  hasCredentials: boolean;
  createdAt: string;
  updatedAt: string;
};

const columns = "id, display_name, username, role, is_active, created_at, updated_at, (length(trim(COALESCE(password_hash, ''))) > 0) AS has_credentials";

function toStaffRole(role: StaffRow["role"]): StaffRole {
  return role === "doctor" ? "practitioner" : role;
}

function toDatabaseRole(role: StaffRole): StaffRow["role"] {
  return role === "practitioner" ? "doctor" : role;
}

function mapStaff(row: StaffRow): StaffMember {
  return { id: row.id, displayName: row.display_name, username: row.username, role: toStaffRole(row.role), isActive: row.is_active === 1, hasCredentials: row.has_credentials === 1, createdAt: row.created_at, updatedAt: row.updated_at };
}

/** Maps a native `SafeStaff` directly, so a committed write is never misreported by a re-read. */
function mapSafeStaff(staff: SafeStaff): StaffMember {
  return { id: staff.id, displayName: staff.displayName, username: staff.username, role: toStaffRole(staff.role), isActive: staff.isActive, hasCredentials: staff.hasCredentials, createdAt: staff.createdAt, updatedAt: staff.updatedAt };
}

async function invokeNative<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    // Native commands reject with a plain error code string; normalize it into
    // an Error so callers can map it to a localized message.
    const message = error instanceof Error ? error.message : String(error);
    throw new DatabaseError(message, { cause: error });
  }
}

export class SqliteStaffRepository implements StaffRepository {
  async list(): Promise<StaffMember[]> {
    try {
      const database = await getDatabase();
      const rows = await database.select<StaffRow[]>(`SELECT ${columns} FROM staff_users ORDER BY display_name COLLATE NOCASE ASC`);
      return rows.map(mapStaff);
    } catch (error) {
      throw toDatabaseError(error, "Unable to load staff members.");
    }
  }

  async findById(id: string): Promise<StaffMember | null> {
    try {
      const database = await getDatabase();
      const rows = await database.select<StaffRow[]>(`SELECT ${columns} FROM staff_users WHERE id = $1`, [id]);
      return rows[0] ? mapStaff(rows[0]) : null;
    } catch (error) {
      throw toDatabaseError(error, "Unable to load the staff member.");
    }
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
