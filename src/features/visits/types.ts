export interface Medicine { medicine: string; dose: string; frequency: string; duration: string; instructions: string }
export interface VisitInput {
  patientId: string; appointmentId: string | null; practitionerId: string | null;
  complaint: string; diagnosis: string; advice: string; notes: string; followUpOn: string | null; medicines: Medicine[];
}
export interface Visit extends VisitInput {
  id: string; practitionerName: string; practitionerSpecialty: string | null; authorName: string | null;
  visitedAt: string; updatedAt: string; revision: number; editable: boolean;
}
export interface VisitPage { visits: Visit[]; nextOffset: number | null }
export interface VisitSuggestions { medicines: string[]; frequencies: string[]; durations: string[] }
