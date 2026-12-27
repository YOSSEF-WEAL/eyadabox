-- Copy the original columns exactly. No timestamp, author or revision is generated.
CREATE TABLE patient_measurements_extended (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  measured_at TEXT NOT NULL,
  systolic REAL, diastolic REAL, weight_kg REAL, height_cm REAL,
  temperature_c REAL, pulse REAL, glucose_mg_dl REAL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  extra_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(extra_json) AND json_type(extra_json)='object'),
  CHECK ((systolic IS NULL)=(diastolic IS NULL)),
  CHECK (systolic IS NOT NULL OR weight_kg IS NOT NULL OR height_cm IS NOT NULL OR temperature_c IS NOT NULL OR pulse IS NOT NULL OR glucose_mg_dl IS NOT NULL OR extra_json <> '{}')
);
INSERT INTO patient_measurements_extended(id,patient_id,author_staff_user_id,measured_at,systolic,diastolic,weight_kg,height_cm,temperature_c,pulse,glucose_mg_dl,revision,created_at,updated_at)
SELECT id,patient_id,author_staff_user_id,measured_at,systolic,diastolic,weight_kg,height_cm,temperature_c,pulse,glucose_mg_dl,revision,created_at,updated_at FROM patient_measurements;
DROP TABLE patient_measurements;
ALTER TABLE patient_measurements_extended RENAME TO patient_measurements;
CREATE INDEX idx_measurements_patient_date ON patient_measurements(patient_id,measured_at DESC);
