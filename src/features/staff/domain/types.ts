export type StaffRole = "admin" | "receptionist" | "practitioner";

export interface StaffMember {
  id: string;
  displayName: string;
  username: string;
  role: StaffRole;
  isActive: boolean;
  hasCredentials: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface SaveStaffMemberInput {
  displayName: string;
  username: string;
  role: StaffRole;
  isActive: boolean;
}

export interface SaveStaffMemberOptions {
  /**
   * Optional first credential. When present the row is created, then the native
   * `admin_create_staff_credentials` command hashes it. Passwords are never
   * stored or read by the frontend.
   */
  password?: string;
}
