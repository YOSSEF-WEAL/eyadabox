CREATE TABLE appointment_series (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  practitioner_id TEXT NOT NULL REFERENCES practitioners(id) ON DELETE CASCADE,
  created_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);
ALTER TABLE appointments ADD COLUMN series_id TEXT REFERENCES appointment_series(id) ON DELETE SET NULL;
CREATE INDEX idx_appointments_series_start ON appointments(series_id,starts_at);
