CREATE TABLE board_reports (
    id INTEGER PRIMARY KEY,
    board_id TEXT NOT NULL REFERENCES boards(id),
    received_at INTEGER NOT NULL,
    body TEXT NOT NULL
);
