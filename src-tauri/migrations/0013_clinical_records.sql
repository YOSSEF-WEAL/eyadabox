CREATE TABLE clinical_courses (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  template_id TEXT NOT NULL,
  template_version INTEGER NOT NULL CHECK (template_version > 0),
  values_json TEXT NOT NULL CHECK (length(CAST(values_json AS BLOB)) <= 65536 AND json_valid(values_json) AND json_type(values_json)='object'),
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('open','closed')),
  started_on TEXT NOT NULL, ended_on TEXT,
  UNIQUE (id,patient_id)
);
CREATE TABLE clinical_entries (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  template_id TEXT NOT NULL,
  template_version INTEGER NOT NULL CHECK (template_version > 0),
  values_json TEXT NOT NULL CHECK (length(CAST(values_json AS BLOB)) <= 65536 AND json_valid(values_json) AND json_type(values_json)='object'),
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  recorded_at TEXT NOT NULL,
  course_id TEXT,
  appointment_id TEXT REFERENCES appointments(id) ON DELETE SET NULL,
  FOREIGN KEY (course_id,patient_id) REFERENCES clinical_courses(id,patient_id)
);
CREATE INDEX idx_courses_patient_date ON clinical_courses(patient_id,started_on DESC,id);
CREATE INDEX idx_entries_patient_date ON clinical_entries(patient_id,recorded_at DESC,id);
CREATE INDEX idx_entries_course ON clinical_entries(course_id);
