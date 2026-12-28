-- Computers beside the owner's own: each has a key of its own and works only
-- after the owner has let it in (ADR 0059).
CREATE TABLE computers (
    id TEXT PRIMARY KEY,
    public_key BLOB NOT NULL UNIQUE,
    name TEXT NOT NULL,
    asked_at INTEGER NOT NULL,
    approved_at INTEGER,
    boards TEXT,
    last_seen_at INTEGER
);
