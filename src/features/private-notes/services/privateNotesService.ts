import { invokeData } from "@/lib/database/nativeClient";
import type { PrivateNote, PrivateNotesStatus } from "../domain/types";

/** Keys never reach the webview; Rust encrypts, decrypts and enforces every permission. */
export const privateNotesService = {
  status: () => invokeData<PrivateNotesStatus>("private_notes_status"),
  /** Extends the idle window; rejects with NOTES_LOCKED once it has passed. */
  touch: () => invokeData<void>("private_notes_touch"),
  lock: () => invokeData<void>("private_notes_lock"),
  /** Returns the recovery key, which is shown once and never stored. */
  enable: (password: string) => invokeData<string>("private_notes_enable", { password }),
  replaceRecoveryKey: (password: string) => invokeData<string>("private_notes_replace_recovery_key", { password }),
  unlock: (password: string) => invokeData<void>("private_notes_unlock", { password }),
  issueCode: (staffUserId: string) => invokeData<string>("private_notes_issue_code", { staffUserId }),
  redeemCode: (password: string, code: string) => invokeData<void>("private_notes_redeem_code", { password, code }),
  recoverAdmin: (username: string, recoveryKey: string, password: string) => invokeData<void>("recover_admin_access", { username, recoveryKey, password }),
  list: (patientId: string) => invokeData<PrivateNote[]>("private_notes_list", { patientId }),
  save: (patientId: string, noteId: string | null, body: string) => invokeData<void>("private_notes_save", { patientId, noteId, body }),
  remove: (patientId: string, noteId: string) => invokeData<void>("private_notes_delete", { patientId, noteId }),
};
