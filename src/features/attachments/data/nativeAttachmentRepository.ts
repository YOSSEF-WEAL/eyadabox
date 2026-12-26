import { invokeData } from "@/lib/database/nativeClient";
import type {
  AttachmentRepository,
  AttachmentInput,
  Attachment,
} from "../domain/types";
export class NativeAttachmentRepository implements AttachmentRepository {
  list(patientId: string) {
    return invokeData<Attachment[]>("attachments_list", { patientId });
  }
  upload(input: AttachmentInput) {
    return invokeData<Attachment | null>("attachments_upload", { input });
  }
  image(attachmentId: string) {
    return invokeData<string>("attachments_image", { attachmentId });
  }
  saveCopy(attachmentId: string) {
    return invokeData<boolean>("attachments_save_copy", { attachmentId });
  }
  delete(attachmentId: string, revision: number) {
    return invokeData<void>("attachments_delete", {
      attachmentId,
      revision,
      confirmation: "DELETE",
    });
  }
  total() {
    return invokeData<number>("attachments_total");
  }
}
