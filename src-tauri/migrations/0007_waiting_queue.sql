CREATE TABLE appointment_queue (
  appointment_id TEXT PRIMARY KEY NOT NULL REFERENCES appointments(id) ON DELETE CASCADE,
  arrived_at TEXT,
  position INTEGER NOT NULL,
  called_at TEXT,
  closed_at TEXT,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0)
);
CREATE INDEX idx_queue_position ON appointment_queue(closed_at, called_at, position);
-- Legacy arrivals have no known arrival time. Preserve that distinction.
INSERT INTO appointment_queue (appointment_id, arrived_at, position)
SELECT id, NULL, row_number() OVER (ORDER BY starts_at,id)*1024
FROM appointments WHERE status='arrived';
