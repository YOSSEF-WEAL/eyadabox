import { invokeData } from "@/lib/database/nativeClient";
import type { SpecialtyInput, SpecialtySelection, SpecialtyPreview } from "./types";
import type { SpecialtyRepository } from "./service";

export class NativeSpecialtyRepository implements SpecialtyRepository {
  get(): Promise<SpecialtySelection> { return invokeData("specialties_get"); }
  preview(input: SpecialtyInput, expectedRevision: number): Promise<SpecialtyPreview> {
    return invokeData("specialties_preview", { input, expectedRevision });
  }
  save(input: SpecialtyInput, expectedRevision: number): Promise<SpecialtySelection> {
    return invokeData("specialties_save", { input, expectedRevision });
  }
}
