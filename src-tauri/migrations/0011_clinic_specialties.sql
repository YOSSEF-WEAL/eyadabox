-- Selection only: never derive it from free-text practitioner specialties.
CREATE TABLE clinic_specialties (
  specialty_id TEXT PRIMARY KEY NOT NULL,
  is_primary INTEGER NOT NULL CHECK (is_primary IN (0, 1)),
  position INTEGER NOT NULL UNIQUE CHECK (position >= 0)
);
CREATE UNIQUE INDEX idx_clinic_specialties_primary ON clinic_specialties(is_primary) WHERE is_primary = 1;
INSERT INTO clinic_specialties(specialty_id, is_primary, position) VALUES ('general', 1, 0);
ALTER TABLE clinic_settings ADD COLUMN specialties_revision INTEGER NOT NULL DEFAULT 1 CHECK (specialties_revision >= 1);
