import type { CreatePatientInput } from "./types";
import { validatePhone } from "./phone.ts";

export function validatePatientInput(
  input: CreatePatientInput,
): CreatePatientInput {
  const fullName = input.fullName.trim();
  if (!fullName) throw new Error("Patient name is required.");
  if (input.dateOfBirth && new Date(input.dateOfBirth) > new Date()) {
    throw new Error("Date of birth cannot be in the future.");
  }

  const phone = validatePhone(input.phone);
  if (!phone.ok) throw new Error(phone.code);

  return {
    ...input,
    fullName,
    phone: phone.value ?? undefined,
    dateOfBirth: input.dateOfBirth || undefined,
    address: input.address?.trim() || undefined,
    notes: input.notes?.trim() || undefined,
  };
}
