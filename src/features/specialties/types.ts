export interface Choice { value: string; label: string }
export interface CatalogueField {
  key: string;
  label: string;
  type: "number" | "int" | "date" | "text" | "long" | "choice" | "multi" | "rows";
  required: boolean;
  retired: boolean;
  unit?: string;
  min?: number;
  max?: number;
  exclusiveMin?: boolean;
  maxLength?: number;
  maxRows?: number;
  default?: number;
  choices?: Choice[];
  fields?: CatalogueField[];
  specialties?: string[];
  whenClosed?: boolean;
}
export interface CatalogueForm {
  id: string;
  label: string;
  version: number;
  kind: "course" | "entry";
  fields: CatalogueField[];
  measurements: string[];
  course?: { forms: string[]; required: boolean };
  rules: string[];
  suggestions?: Record<string, Record<string, string[]>>;
  specialtyLabels?: Record<string, string>;
}
export interface CatalogueMeasurement {
  key: string;
  label: string;
  unit: string;
  min: number;
  max: number;
  exclusiveMin: boolean;
}
export interface Specialty { id: string; label: string; forms: string[]; measurements: string[] }
export interface Catalogue { version: number; specialties: Specialty[]; measurements: CatalogueMeasurement[]; forms: CatalogueForm[] }
export interface SpecialtyInput { primary: string; additional: string[] }
export interface SpecialtySelection extends SpecialtyInput { revision: number }
export interface HiddenForm { formId: string; recordCount: number }
export interface SpecialtyPreview {
  revision: number;
  added: string[];
  hidden: HiddenForm[];
  addedMeasurements: string[];
  hiddenMeasurements: string[];
}
