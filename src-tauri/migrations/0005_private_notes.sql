-- Confidential clinical notes. Bodies and every stored copy of the notes key are encrypted.
CREATE TABLE IF NOT EXISTS private_notes_keyring (
  staff_user_id TEXT PRIMARY KEY NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,
  kdf_salt BLOB NOT NULL,
  kdf_memory_kib INTEGER NOT NULL,
  kdf_iterations INTEGER NOT NULL,
  wrap_nonce BLOB NOT NULL,
  wrapped_key BLOB NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS private_notes_recovery (
  id TEXT PRIMARY KEY NOT NULL CHECK (id = 'default'),
  wrap_nonce BLOB NOT NULL,
  wrapped_key BLOB NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS private_notes_grants (
  staff_user_id TEXT PRIMARY KEY NOT NULL REFERENCES staff_users(id) ON DELETE CASCADE,
  wrap_nonce BLOB NOT NULL,
  wrapped_key BLOB NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS patient_private_notes (
  id TEXT PRIMARY KEY NOT NULL,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE CASCADE,
  author_staff_user_id TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  note_nonce BLOB NOT NULL,
  ciphertext BLOB NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_patient_private_notes_patient ON patient_private_notes(patient_id, created_at);
