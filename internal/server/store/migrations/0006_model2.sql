-- State model 2 (ADR 0020): which state model each board speaks, and the
-- 4-digit pairing code the teacher types on the phone.
ALTER TABLE boards ADD COLUMN state_model INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pairings ADD COLUMN code_hash BLOB;
ALTER TABLE pairings ADD COLUMN code_tries INTEGER NOT NULL DEFAULT 0;
