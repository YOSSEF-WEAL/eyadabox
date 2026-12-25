export interface PrivateNotesStatus {
  enabled: boolean;
  hasAccess: boolean;
  unlocked: boolean;
}

export interface PrivateNote {
  id: string;
  /** `null` when the stored note is damaged and could not be authenticated. */
  body: string | null;
  authorName: string | null;
  canEdit: boolean;
  createdAt: string;
  updatedAt: string;
}
