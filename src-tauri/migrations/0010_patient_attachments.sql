CREATE TABLE patient_attachments (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  appointment_id TEXT REFERENCES appointments(id) ON DELETE SET NULL,
  category TEXT NOT NULL CHECK (category IN ('lab','imaging','photo','other')),
  title TEXT,
  file_date TEXT NOT NULL,
  mime_type TEXT NOT NULL CHECK (mime_type IN ('image/jpeg','image/png','image/webp','application/pdf')),
  size_bytes INTEGER NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 10000000),
  uploaded_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL
);
CREATE INDEX idx_attachments_patient_date ON patient_attachments(patient_id,file_date DESC,created_at DESC);
CREATE INDEX idx_attachments_appointment ON patient_attachments(appointment_id);
CREATE TABLE patient_attachment_bytes (
  attachment_id TEXT PRIMARY KEY NOT NULL REFERENCES patient_attachments(id) ON DELETE CASCADE,
  bytes BLOB NOT NULL CHECK (length(bytes)>0 AND length(bytes)<=10000000)
);
