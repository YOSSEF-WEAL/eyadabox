import type { Medicine, VisitInput } from "./types";

export type VisitDraft = Omit<VisitInput, "patientId">;
export type VisitIssue = "empty" | "doctor" | "medicine" | "followUp";
export const emptyMedicine = (): Medicine => ({ medicine: "", dose: "", frequency: "", duration: "", instructions: "" });
const filled = (item: Medicine) => Object.values(item).some((value) => value.trim());

/** Rows left completely blank are dropped; a row with details but no name is reported, never lost. */
export function visitInput(patientId: string, draft: VisitDraft): VisitInput {
  return { ...draft, patientId, followUpOn: draft.followUpOn || null, appointmentId: draft.appointmentId || null, practitionerId: draft.practitionerId || null, medicines: draft.medicines.filter(filled) };
}
export function visitIssue(draft: VisitDraft, visitedOn: string, keepsDoctor: boolean): VisitIssue | null {
  const medicines = draft.medicines.filter(filled);
  if (medicines.some((item) => !item.medicine.trim())) return "medicine";
  if (!medicines.length && ![draft.complaint, draft.diagnosis, draft.advice, draft.notes].some((value) => value.trim())) return "empty";
  if (!draft.practitionerId && !keepsDoctor) return "doctor";
  return draft.followUpOn && draft.followUpOn < visitedOn ? "followUp" : null;
}
