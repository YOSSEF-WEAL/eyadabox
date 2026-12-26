CREATE TABLE practitioner_time_off (
  id TEXT PRIMARY KEY NOT NULL,
  practitioner_id TEXT NOT NULL REFERENCES practitioners(id) ON DELETE CASCADE,
  first_date TEXT NOT NULL,
  last_date TEXT NOT NULL CHECK (last_date >= first_date),
  reason TEXT,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX idx_time_off_practitioner_dates ON practitioner_time_off(practitioner_id, first_date, last_date);
