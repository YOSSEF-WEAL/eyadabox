import type { AttachmentInput, AttachmentRepository } from "../domain/types";
import { validateAttachment, safeImageUrl } from "../domain/validation.ts";
export class AttachmentService {
  private repository: AttachmentRepository;
  constructor(repository: AttachmentRepository) {
    this.repository = repository;
  }
  list(patientId: string) {
    return this.repository.list(patientId);
  }
  upload(input: AttachmentInput) {
    return this.repository.upload(validateAttachment(input));
  }
  async image(attachmentId: string) {
    const url = await this.repository.image(attachmentId);
    if (!safeImageUrl(url)) throw new Error("ATTACHMENT_DAMAGED");
    return url;
  }
  saveCopy(attachmentId: string) {
    return this.repository.saveCopy(attachmentId);
  }
  delete(attachmentId: string, revision: number) {
    return this.repository.delete(attachmentId, revision);
  }
  total() {
    return this.repository.total();
  }
}
