-- One short visit record with its prescription. Detailed examinations stay in clinical_entries.
CREATE TABLE visits (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  appointment_id TEXT UNIQUE REFERENCES appointments(id) ON DELETE SET NULL,
  practitioner_id TEXT REFERENCES practitioners(id) ON DELETE SET NULL,
  practitioner_name TEXT NOT NULL,
  complaint TEXT NOT NULL DEFAULT '',
  diagnosis TEXT NOT NULL DEFAULT '',
  advice TEXT NOT NULL DEFAULT '',
  notes TEXT NOT NULL DEFAULT '',
  follow_up_on TEXT,
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  visited_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0)
);
CREATE INDEX idx_visits_patient_date ON visits(patient_id, visited_at DESC, id);
CREATE INDEX idx_visits_practitioner ON visits(practitioner_id);
CREATE TABLE prescription_items (
  visit_id TEXT NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  medicine TEXT NOT NULL,
  dose TEXT NOT NULL DEFAULT '',
  frequency TEXT NOT NULL DEFAULT '',
  duration TEXT NOT NULL DEFAULT '',
  instructions TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (visit_id, position)
);
