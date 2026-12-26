const keys: Record<string, string> = {
  ATTACHMENT_INVALID: "invalid",
  ATTACHMENT_TYPE: "type",
  ATTACHMENT_EXTENSION: "extension",
  ATTACHMENT_EMPTY: "empty",
  ATTACHMENT_TOO_LARGE: "tooLarge",
  ATTACHMENT_FILE_UNAVAILABLE: "file",
  ATTACHMENT_FILE_CHANGED: "changed",
  ATTACHMENT_SESSION_CHANGED: "session",
  ATTACHMENT_APPOINTMENT: "appointment",
  ATTACHMENT_DAMAGED: "damaged",
  ATTACHMENT_PDF_SAVE_ONLY: "pdf",
  ATTACHMENT_CONFIRMATION: "confirmation",
  ATTACHMENT_STALE: "stale",
  ATTACHMENT_DESTINATION_PROTECTED: "protected",
};
export function attachmentErrorKey(error: unknown): string {
  const code = error instanceof Error ? error.message : String(error);
  return `clinic.attachments.errors.${keys[code] ?? "failed"}`;
}
