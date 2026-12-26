export type AttachmentCategory = "lab" | "imaging" | "photo" | "other";
export interface AttachmentInput {
  patientId: string;
  appointmentId: string | null;
  category: AttachmentCategory;
  title: string | null;
  fileDate: string;
}
export interface Attachment {
  id: string;
  patientId: string;
  appointmentId: string | null;
  category: AttachmentCategory;
  title: string | null;
  fileDate: string;
  mimeType:
    "image/jpeg" | "image/png" | "image/webp" | "application/pdf" | null;
  sizeBytes: number | null;
  revision: number;
}
export interface AttachmentRepository {
  list(patientId: string): Promise<Attachment[]>;
  upload(input: AttachmentInput): Promise<Attachment | null>;
  image(attachmentId: string): Promise<string>;
  saveCopy(attachmentId: string): Promise<boolean>;
  delete(attachmentId: string, revision: number): Promise<void>;
  total(): Promise<number>;
}
