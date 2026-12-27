import { invoke } from "@tauri-apps/api/core";
import i18n from "@/i18n";
import { getDatabase } from "./client";
import { DatabaseError } from "./errors";

const messageKeys: Record<string, string> = {
  DATA_INVALID: "clinic.dataErrors.invalid",
  DATA_NOT_FOUND: "clinic.dataErrors.notFound",
  DATA_UNAVAILABLE: "clinic.dataErrors.unavailable",
  DATA_UNAUTHENTICATED: "clinic.dataErrors.unauthenticated",
  DATA_FORBIDDEN: "clinic.dataErrors.forbidden",
  AUTH_UNAVAILABLE: "clinic.dataErrors.unavailable",
};

/** Rejections are stable native codes; existing feature-specific codes reach their UI mapper. */
export async function invokeData<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    await getDatabase();
    return await invoke<T>(command, args);
  } catch (error) {
    const code = error instanceof Error ? error.message : String(error);
    const key = messageKeys[code];
    const featureCode =
      /^(STAFF_[A-Z_]+|NOTES_[A-Z_]+|TIME_OFF_[A-Z_]+|QUEUE_[A-Z_]+|MEDICAL_[A-Z_]+|SERIES_[A-Z_]+|ATTACHMENT_[A-Z_]+|SPECIALTY_[A-Z_]+|CLINICAL_[A-Z_]+|BILLING_[A-Z_]+|VISIT_[A-Z_]+|APPOINTMENT_TIME_OFF|AUTH_INVALID_CREDENTIALS|AUTH_ACCOUNT_LOCKED|AUTH_PASSWORD_WEAK|DANGER_ZONE_FORBIDDEN|PATIENT_ARCHIVED|PATIENT_PHONE_INVALID|APPOINTMENT_CONFLICT)$/.test(
        code,
      );
    const message = key
      ? i18n.t(key)
      : featureCode
        ? code
        : i18n.t("clinic.dataErrors.unavailable");
    throw new DatabaseError(message, { cause: error });
  }
}
