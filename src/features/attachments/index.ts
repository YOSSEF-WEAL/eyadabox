import { NativeAttachmentRepository } from "./data/nativeAttachmentRepository";
import { AttachmentService } from "./services/attachmentService";
export const attachmentService = new AttachmentService(
  new NativeAttachmentRepository(),
);
export type {
  Attachment,
  AttachmentInput,
  AttachmentCategory,
} from "./domain/types";
