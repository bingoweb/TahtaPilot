CREATE TABLE boards (
    id TEXT PRIMARY KEY NOT NULL,
    public_key BLOB NOT NULL UNIQUE,
    name TEXT NOT NULL,
    enrolled_at INTEGER NOT NULL,
    last_seen_at INTEGER
);

CREATE TABLE devices (
    id TEXT PRIMARY KEY NOT NULL,
    board_id TEXT NOT NULL REFERENCES boards(id),
    public_key BLOB NOT NULL,
    name TEXT NOT NULL,
    approved_at INTEGER NOT NULL,
    revoked_at INTEGER,
    UNIQUE (board_id, public_key),
    UNIQUE (board_id, id)
);

CREATE TABLE invites (
    id TEXT PRIMARY KEY NOT NULL,
    board_id TEXT NOT NULL REFERENCES boards(id),
    expires_at INTEGER NOT NULL,
    used_at INTEGER
);
CREATE INDEX invites_board ON invites(board_id);

CREATE TABLE pairings (
    id TEXT PRIMARY KEY NOT NULL,
    board_id TEXT NOT NULL REFERENCES boards(id),
    device_public_key BLOB NOT NULL,
    device_name TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX pairings_board ON pairings(board_id);

CREATE TABLE leases (
    id TEXT PRIMARY KEY NOT NULL,
    board_id TEXT NOT NULL REFERENCES boards(id),
    device_id TEXT NOT NULL,
    granted_at INTEGER NOT NULL,
    last_heartbeat_at INTEGER NOT NULL,
    ended_at INTEGER,
    end_reason TEXT,
    FOREIGN KEY (board_id, device_id) REFERENCES devices(board_id, id)
);
CREATE UNIQUE INDEX leases_active_board ON leases(board_id) WHERE ended_at IS NULL;
CREATE INDEX leases_device ON leases(board_id, device_id);

CREATE TABLE queue (
    board_id TEXT NOT NULL REFERENCES boards(id),
    seq INTEGER NOT NULL CHECK (seq > 0),
    envelope BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (board_id, seq)
);
