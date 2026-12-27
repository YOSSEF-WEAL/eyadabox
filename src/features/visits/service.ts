import { invokeData } from "@/lib/database/nativeClient";
import type { Visit, VisitInput, VisitPage, VisitSuggestions } from "./types";

export const visitService = {
  list: (patientId: string, offset: number) => invokeData<VisitPage>("visits_list", { patientId, offset }),
  suggestions: () => invokeData<VisitSuggestions>("visit_suggestions"),
  save: (input: VisitInput, existing?: Visit) => invokeData<Visit>("visit_save", { visitId: existing?.id ?? null, expectedRevision: existing?.revision ?? null, input }),
  delete: (visit: Visit) => invokeData<void>("visit_delete", { visitId: visit.id, expectedRevision: visit.revision, confirmation: "DELETE" }),
};
