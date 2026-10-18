import type { SaveStaffMemberInput } from "./types";

const USERNAME_PATTERN = /^[a-zA-Z0-9._-]{3,50}$/;

export const STAFF_PASSWORD_MIN_LENGTH = 10;
export const STAFF_PASSWORD_MAX_LENGTH = 200;

export function validateStaffMemberInput(input: SaveStaffMemberInput): SaveStaffMemberInput {
  const displayName = input.displayName.trim();
  const username = input.username.trim().toLocaleLowerCase();

  if (!displayName) throw new Error("STAFF_NAME_REQUIRED");
  if (!USERNAME_PATTERN.test(username)) throw new Error("STAFF_USERNAME_INVALID");
  if (!(["admin", "receptionist", "practitioner"] as const).includes(input.role)) throw new Error("STAFF_ROLE_INVALID");

  return { ...input, displayName, username };
}

/**
 * Mirrors the native password policy (10–200 characters) so the same rule is
 * enforced before the `admin_create_staff_credentials` / `admin_reset_staff_password`
 * commands are invoked. The value itself is only ever passed to the native
 * command; it is never persisted or logged by the frontend.
 */
export function validateNewPassword(password: string): void {
  const value = password ?? "";
  if (value.length < STAFF_PASSWORD_MIN_LENGTH || value.length > STAFF_PASSWORD_MAX_LENGTH) {
    throw new Error("STAFF_PASSWORD_WEAK");
  }
}
