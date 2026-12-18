-- Step 5.10: only Rust boards (state model 2) remain; every pairing carries a code.
ALTER TABLE boards DROP COLUMN state_model;
