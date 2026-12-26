CREATE TABLE patient_medical_profiles (
  patient_id TEXT PRIMARY KEY NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  allergy_state TEXT NOT NULL CHECK (allergy_state IN ('not_recorded','none_known','recorded')),
  allergies_json TEXT NOT NULL CHECK (json_valid(allergies_json) AND json_type(allergies_json)='array'),
  chronic_conditions TEXT NOT NULL DEFAULT '',
  current_medications TEXT NOT NULL DEFAULT '',
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  updated_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  updated_at TEXT NOT NULL,
  CHECK ((allergy_state='recorded' AND json_array_length(allergies_json)>0) OR (allergy_state<>'recorded' AND json_array_length(allergies_json)=0))
);
CREATE TABLE patient_measurements (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  measured_at TEXT NOT NULL,
  systolic REAL, diastolic REAL, weight_kg REAL, height_cm REAL,
  temperature_c REAL, pulse REAL, glucose_mg_dl REAL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  CHECK ((systolic IS NULL)=(diastolic IS NULL)),
  CHECK (systolic IS NOT NULL OR weight_kg IS NOT NULL OR height_cm IS NOT NULL OR temperature_c IS NOT NULL OR pulse IS NOT NULL OR glucose_mg_dl IS NOT NULL)
);
CREATE INDEX idx_measurements_patient_date ON patient_measurements(patient_id,measured_at DESC);
