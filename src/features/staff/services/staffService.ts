import type { StaffRepository } from "../data/staffRepository";
import type { SaveStaffMemberInput, SaveStaffMemberOptions, StaffMember } from "../domain/types";
import { validateNewPassword, validateStaffMemberInput } from "../domain/validation.ts";

export class StaffService {
  private readonly repository: StaffRepository;

  constructor(repository: StaffRepository) {
    this.repository = repository;
  }

  list(): Promise<StaffMember[]> { return this.repository.list(); }
  findById(id: string): Promise<StaffMember | null> { return this.repository.findById(id); }

  async create(input: SaveStaffMemberInput, options: SaveStaffMemberOptions = {}): Promise<StaffMember> {
    const next = validateStaffMemberInput(input);
    if (options.password) validateNewPassword(options.password);

    // The password is hashed inside the same native transaction as the insert,
    // so creation cannot partially succeed. The plaintext never leaves here.
    return this.repository.create(next, options.password ?? null);
  }

  async update(id: string, input: SaveStaffMemberInput): Promise<StaffMember> {
    const next = validateStaffMemberInput(input);
    const current = await this.repository.findById(id);
    if (!current) throw new Error("STAFF_NOT_FOUND");

    const removesActiveAdmin = current.role === "admin" && current.isActive && (next.role !== "admin" || !next.isActive);
    if (removesActiveAdmin) {
      const activeAdminCount = (await this.repository.list()).filter((member) => member.role === "admin" && member.isActive).length;
      if (activeAdminCount <= 1) throw new Error("STAFF_LAST_ACTIVE_ADMIN_REQUIRED");
    }

    return this.repository.update(id, next);
  }

  /**
   * Provisions or resets a staff member's login credential through the native
   * admin commands. Members without a credential get one created; members who
   * already have one get it reset (which also invalidates their sessions).
   */
  async setPassword(id: string, password: string): Promise<void> {
    validateNewPassword(password);
    const current = await this.repository.findById(id);
    if (!current) throw new Error("STAFF_NOT_FOUND");
    if (current.hasCredentials) await this.repository.resetPassword(id, password);
    else await this.repository.createCredentials(id, password);
  }
}
