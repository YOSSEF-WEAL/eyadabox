import { isLocalDate } from "../../reports/domain/dateRange.ts";
import type { AttachmentInput, AttachmentCategory } from "./types";
export const categories: AttachmentCategory[] = [
  "lab",
  "imaging",
  "photo",
  "other",
];
export function validateAttachment(input: AttachmentInput): AttachmentInput {
  const patientId = input.patientId?.trim(),
    appointmentId = input.appointmentId?.trim() || null,
    title = input.title?.trim() || null;
  if (
    !patientId ||
    patientId.length > 200 ||
    patientId.includes("\0") ||
    (appointmentId &&
      (appointmentId.length > 200 || appointmentId.includes("\0"))) ||
    !categories.includes(input.category) ||
    !isLocalDate(input.fileDate) ||
    (title && ([...title].length > 200 || title.includes("\0")))
  )
    throw new Error("ATTACHMENT_INVALID");
  return {
    patientId,
    appointmentId,
    category: input.category,
    title,
    fileDate: input.fileDate,
  };
}
export function isImage(attachment: { mimeType: string | null }): boolean {
  return ["image/jpeg", "image/png", "image/webp"].includes(
    attachment.mimeType ?? "",
  );
}
export function safeImageUrl(value: string): boolean {
  return /^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(
    value,
  );
}
