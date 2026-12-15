package store

import (
	"context"
	"database/sql"
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

func TestOpenMigratesEmptyDatabase(t *testing.T) {
	t.Parallel()
	db := openTestDB(t)
	ctx := context.Background()
	for query, want := range map[string]string{
		"PRAGMA journal_mode": "wal",
		"PRAGMA foreign_keys": "1",
		"PRAGMA user_version": "6",
	} {
		var got string
		if err := db.QueryRowContext(ctx, query).Scan(&got); err != nil || got != want {
			t.Fatalf("%s = %q, %v; want %q", query, got, err, want)
		}
	}
	want := map[string][]string{
		"boards":        {"id", "public_key", "name", "enrolled_at", "last_seen_at", "queue_seq", "state_model"},
		"devices":       {"id", "board_id", "public_key", "name", "approved_at", "revoked_at"},
		"invites":       {"id", "board_id", "expires_at", "used_at"},
		"pairings":      {"id", "board_id", "device_public_key", "device_name", "status", "created_at", "code_hash", "code_tries"},
		"leases":        {"id", "board_id", "device_id", "granted_at", "last_heartbeat_at", "ended_at", "end_reason"},
		"queue":         {"board_id", "seq", "envelope", "created_at"},
		"board_reports": {"id", "board_id", "received_at", "body"},
		"lab_commands":  {"id", "board_id", "kind", "args", "created_at", "delivered_at", "attempts", "done_at", "ok", "error", "data"},
		"field_events":  {"board_id", "at", "kind", "value", "detail"},
	}
	rows, err := db.QueryContext(ctx, "SELECT name FROM sqlite_schema WHERE type = 'table'")
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for rows.Next() {
		var name string
		if err := rows.Scan(&name); err != nil {
			t.Fatal(err)
		}
		names = append(names, name)
	}
	if err := rows.Err(); err != nil {
		t.Fatal(err)
	}
	if err := rows.Close(); err != nil {
		t.Fatal(err)
	}
	if len(names) != len(want) {
		t.Fatalf("tables = %v", names)
	}
	for _, name := range names {
		cols, err := db.QueryContext(ctx, "SELECT name FROM pragma_table_info(?)", name)
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for cols.Next() {
			var column string
			if err := cols.Scan(&column); err != nil {
				t.Fatal(err)
			}
			got = append(got, column)
		}
		if err := cols.Err(); err != nil {
			t.Fatal(err)
		}
		if err := cols.Close(); err != nil {
			t.Fatal(err)
		}
		if !reflect.DeepEqual(got, want[name]) {
			t.Fatalf("%s columns = %v; want %v", name, got, want[name])
		}
	}
}

func TestReopenIsNoOpAndPreservesData(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	path := filepath.Join(t.TempDir(), "nested", "tahta #1.db")
	db, err := Open(ctx, path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = db.Close() })
	seed(t, db)
	var before int
	if err := db.QueryRowContext(ctx, "PRAGMA schema_version").Scan(&before); err != nil {
		t.Fatal(err)
	}
	if err := db.Close(); err != nil {
		t.Fatal(err)
	}
	db, err = Open(ctx, path)
	if err != nil {
		t.Fatal(err)
	}
	var after, count int
	if err := db.QueryRowContext(ctx, "PRAGMA schema_version").Scan(&after); err != nil {
		t.Fatal(err)
	}
	if after != before {
		t.Fatalf("schema version changed: %d -> %d", before, after)
	}
	for _, table := range []string{"boards", "devices", "invites", "pairings", "leases", "queue"} {
		if err := db.QueryRowContext(ctx, "SELECT count(*) FROM "+table).Scan(&count); err != nil {
			t.Fatal(err)
		}
		if count != 1 {
			t.Fatalf("%s count = %d; want 1", table, count)
		}
	}
}

func TestRelationalConstraints(t *testing.T) {
	t.Parallel()
	tests := []struct{ name, query string }{
		{"orphan device", "INSERT INTO devices VALUES ('d2', 'missing', X'02', 'Phone', 1, NULL)"},
		{"orphan invite", "INSERT INTO invites VALUES ('i2', 'missing', 60, NULL)"},
		{"orphan pairing", "INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at) VALUES ('p2', 'missing', X'02', 'Phone', 'pending_approval', 1)"},
		{"orphan queue", "INSERT INTO queue VALUES ('missing', 1, X'7B7D', 1)"},
		{"duplicate sequence", "INSERT INTO queue VALUES ('b1', 1, X'7B7D', 1)"},
		{"second active lease", "INSERT INTO leases VALUES ('l2', 'b1', 'd1', 2, 2, NULL, NULL)"},
		{"device on another board", "INSERT INTO leases VALUES ('l2', 'b2', 'd1', 2, 2, NULL, NULL)"},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			db := openTestDB(t)
			seed(t, db)
			mustExec(t, db, "INSERT INTO boards (id, public_key, name, enrolled_at, queue_seq) VALUES ('b2', X'02', 'Board 2', 1, 0)")
			if _, err := db.ExecContext(context.Background(), tt.query); err == nil {
				t.Fatal("invalid relation was accepted")
			}
		})
	}
	// An ended lease must not prevent the next lease, and sequences belong to a board.
	db := openTestDB(t)
	seed(t, db)
	mustExec(t, db, "UPDATE leases SET ended_at = 2, end_reason = 'released' WHERE id = 'l1'")
	mustExec(t, db, "INSERT INTO leases VALUES ('l2', 'b1', 'd1', 3, 3, NULL, NULL)")
	mustExec(t, db, "INSERT INTO boards (id, public_key, name, enrolled_at, queue_seq) VALUES ('b2', X'02', 'Board 2', 1, 0)")
	mustExec(t, db, "INSERT INTO queue VALUES ('b2', 1, X'7B7D', 1)")
}

func TestConnectionSettingsSurviveReconnection(t *testing.T) {
	t.Parallel()
	db := openTestDB(t)
	db.SetMaxIdleConns(0)
	for range 2 {
		var enabled int
		if err := db.QueryRowContext(context.Background(), "PRAGMA foreign_keys").Scan(&enabled); err != nil {
			t.Fatal(err)
		}
		if enabled != 1 {
			t.Fatal("foreign keys disabled on replacement connection")
		}
		var timeout int
		if err := db.QueryRowContext(context.Background(), "PRAGMA busy_timeout").Scan(&timeout); err != nil {
			t.Fatal(err)
		}
		if timeout <= 0 {
			t.Fatal("busy timeout missing on replacement connection")
		}
	}
}

func TestOpenRejectsInvalidDatabase(t *testing.T) {
	t.Parallel()
	badFile := filepath.Join(t.TempDir(), "corrupt.db")
	if err := os.WriteFile(badFile, []byte("not a SQLite database"), 0600); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	for _, tt := range []struct {
		name, path string
		ctx        context.Context
	}{
		{"empty path", "", context.Background()},
		{"directory", t.TempDir(), context.Background()},
		{"corrupt", badFile, context.Background()},
		{"canceled", filepath.Join(t.TempDir(), "db"), ctx},
	} {
		t.Run(tt.name, func(t *testing.T) {
			db, err := Open(tt.ctx, tt.path)
			if err == nil || db != nil {
				if db != nil {
					_ = db.Close()
				}
				t.Fatalf("Open = %v, %v; want nil and error", db, err)
			}
		})
	}
}

func openTestDB(t *testing.T) *sql.DB {
	t.Helper()
	db, err := Open(context.Background(), filepath.Join(t.TempDir(), "server.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := db.Close(); err != nil {
			t.Error(err)
		}
	})
	return db
}

func seed(t *testing.T, db *sql.DB) {
	t.Helper()
	for _, query := range []string{
		"INSERT INTO boards (id, public_key, name, enrolled_at, queue_seq) VALUES ('b1', X'01', 'Board', 1, 0)",
		"INSERT INTO devices VALUES ('d1', 'b1', X'01', 'Phone', 1, NULL)",
		"INSERT INTO invites VALUES ('i1', 'b1', 60, NULL)",
		"INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at) VALUES ('p1', 'b1', X'01', 'Phone', 'pending_approval', 1)",
		"INSERT INTO leases VALUES ('l1', 'b1', 'd1', 1, 1, NULL, NULL)",
		"INSERT INTO queue VALUES ('b1', 1, X'7B7D', 1)",
	} {
		mustExec(t, db, query)
	}
}

func mustExec(t *testing.T, db *sql.DB, query string) {
	t.Helper()
	if _, err := db.ExecContext(context.Background(), query); err != nil {
		t.Fatal(err)
	}
}
