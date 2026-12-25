const messageKeys: Record<string, string> = {
  AUTH_INVALID_CREDENTIALS: "passwordInvalid",
  AUTH_ACCOUNT_LOCKED: "accountLocked",
  AUTH_PASSWORD_WEAK: "passwordWeak",
  NOTES_LOCKED: "locked",
  NOTES_FORBIDDEN: "forbidden",
  NOTES_EDIT_FORBIDDEN: "editForbidden",
  NOTES_ACCESS_REQUIRED: "accessRequired",
  NOTES_ALREADY_ENABLED: "alreadyEnabled",
  NOTES_CODE_INVALID: "codeInvalid",
  NOTES_KEY_DAMAGED: "keyDamaged",
  NOTES_RECOVERY_INVALID: "recoveryInvalid",
  NOTES_STAFF_INELIGIBLE: "staffIneligible",
  PATIENT_ARCHIVED: "patientArchived",
};

export function privateNotesErrorCode(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Translation key for a native error, with a generic message for anything unexpected. */
export function privateNotesErrorKey(error: unknown): string {
  return `clinic.privateNotes.errors.${messageKeys[privateNotesErrorCode(error)] ?? "unavailable"}`;
}
