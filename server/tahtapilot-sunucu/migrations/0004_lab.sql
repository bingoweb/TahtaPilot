CREATE TABLE lab_commands (
    id TEXT PRIMARY KEY,
    board_id TEXT NOT NULL REFERENCES boards(id),
    kind TEXT NOT NULL,
    args TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    delivered_at INTEGER,
    attempts INTEGER NOT NULL DEFAULT 0,
    done_at INTEGER,
    ok INTEGER,
    error TEXT,
    data TEXT
);
CREATE INDEX lab_commands_board_done ON lab_commands(board_id, done_at);
