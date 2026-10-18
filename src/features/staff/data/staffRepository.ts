import type { SaveStaffMemberInput, StaffMember } from "../domain/types";

export interface StaffRepository {
  list(): Promise<StaffMember[]>;
  findById(id: string): Promise<StaffMember | null>;
  /**
   * Atomically creates the staff row, and (when `password` is supplied) hashes
   * it in the same native transaction. Never a two-step write.
   */
  create(input: SaveStaffMemberInput, password?: string | null): Promise<StaffMember>;
  /** Atomically updates profile + role + active state through the native guard. */
  update(id: string, input: SaveStaffMemberInput): Promise<StaffMember>;
  /** Creates the first credential for an existing active staff record. */
  createCredentials(id: string, password: string): Promise<void>;
  /** Resets the credential of an existing credentialed staff record. */
  resetPassword(id: string, password: string): Promise<void>;
}
