import { invokeData } from "@/lib/database/nativeClient";
import type { Practitioner, SavePractitionerInput } from "../domain/types";
import type { PractitionerRepository } from "./practitionerRepository";

export class SqlitePractitionerRepository implements PractitionerRepository {
  list(includeInactive = false): Promise<Practitioner[]> { return invokeData("practitioners_list", { includeInactive }); }
  findById(id: string): Promise<Practitioner | null> { return invokeData("practitioners_find", { practitionerId: id }); }
  create(input: SavePractitionerInput): Promise<Practitioner> {
    return invokeData("practitioners_save", { practitionerId: null, input });
  }
  update(id: string, input: SavePractitionerInput): Promise<Practitioner> {
    return invokeData("practitioners_save", { practitionerId: id, input });
  }
}
