package store

import (
	"context"
	"io/fs"
	"strings"
	"testing"
	"testing/fstest"
)

func TestMigrationsOrderedAndIdempotent(t *testing.T) {
	t.Parallel()
	db := openTestDB(t)
	seed(t, db)
	initial, err := fs.ReadFile(migrations, "migrations/0001_init.sql")
	if err != nil {
		t.Fatal(err)
	}
	queueSeq, err := fs.ReadFile(migrations, "migrations/0002_queue_seq.sql")
	if err != nil {
		t.Fatal(err)
	}
	reports, err := fs.ReadFile(migrations, "migrations/0003_reports.sql")
	if err != nil {
		t.Fatal(err)
	}
	lab, err := fs.ReadFile(migrations, "migrations/0004_lab.sql")
	if err != nil {
		t.Fatal(err)
	}
	field, err := fs.ReadFile(migrations, "migrations/0005_field.sql")
	if err != nil {
		t.Fatal(err)
	}
	model2, err := fs.ReadFile(migrations, "migrations/0006_model2.sql")
	if err != nil {
		t.Fatal(err)
	}
	model1Gone, err := fs.ReadFile(migrations, "migrations/0007_model1_gone.sql")
	if err != nil {
		t.Fatal(err)
	}
	source := fstest.MapFS{
		"migrations/0001_init.sql":        {Data: initial},
		"migrations/0002_queue_seq.sql":   {Data: queueSeq},
		"migrations/0003_reports.sql":     {Data: reports},
		"migrations/0004_lab.sql":         {Data: lab},
		"migrations/0005_field.sql":       {Data: field},
		"migrations/0006_model2.sql":      {Data: model2},
		"migrations/0007_model1_gone.sql": {Data: model1Gone},
		"migrations/0008_marker.sql":      {Data: []byte("CREATE TABLE marker (name TEXT); INSERT INTO marker SELECT name FROM boards;")},
	}
	for range 2 {
		if err := migrate(context.Background(), db, source); err != nil {
			t.Fatal(err)
		}
	}
	var count, version int
	if err := db.QueryRow("SELECT count(*) FROM marker WHERE name = 'Board'").Scan(&count); err != nil {
		t.Fatal(err)
	}
	if count != 1 {
		t.Fatalf("migration applied more than once: count=%d", count)
	}
	if err := db.QueryRow("PRAGMA user_version").Scan(&version); err != nil {
		t.Fatal(err)
	}
	if version != 8 {
		t.Fatalf("version=%d; want 8", version)
	}

	source["migrations/0009_broken.sql"] = &fstest.MapFile{Data: []byte("UPDATE boards SET name = 'Changed'; CREATE TABLE partial (id TEXT); INVALID SQL;")}
	if err := migrate(context.Background(), db, source); err == nil || !strings.Contains(err.Error(), "0009_broken.sql") {
		t.Fatalf("broken migration error=%v", err)
	}
	var name string
	if err := db.QueryRow("SELECT name FROM boards WHERE id = 'b1'").Scan(&name); err != nil {
		t.Fatal(err)
	}
	if name != "Board" {
		t.Fatalf("failed migration changed existing data: %q", name)
	}
	if err := db.QueryRow("SELECT count(*) FROM sqlite_schema WHERE name = 'partial'").Scan(&count); err != nil {
		t.Fatal(err)
	}
	if count != 0 {
		t.Fatal("failed migration left a partial table")
	}
	if err := db.QueryRow("PRAGMA user_version").Scan(&version); err != nil {
		t.Fatal(err)
	}
	if version != 8 {
		t.Fatalf("failed migration advanced version to %d", version)
	}
}

func TestMigrationsRejectInvalidSequence(t *testing.T) {
	t.Parallel()
	for _, tt := range []struct {
		name  string
		files fstest.MapFS
	}{
		{"empty", fstest.MapFS{}},
		{"missing first", fstest.MapFS{"migrations/0002_start.sql": {Data: []byte("SELECT 1;")}}},
		{"gap", fstest.MapFS{"migrations/0001_start.sql": {}, "migrations/0003_gap.sql": {}}},
		{"duplicate version", fstest.MapFS{"migrations/0001_a.sql": {}, "migrations/0001_b.sql": {}}},
	} {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			if err := migrate(context.Background(), openTestDB(t), tt.files); err == nil {
				t.Fatal("invalid migration sequence was accepted")
			}
		})
	}
}

func TestMigrationsRejectNewerDatabase(t *testing.T) {
	t.Parallel()
	db := openTestDB(t)
	seed(t, db)
	mustExec(t, db, "PRAGMA user_version = 99")
	if err := migrate(context.Background(), db, migrations); err == nil {
		t.Fatal("newer database schema was accepted")
	}
	var version int
	if err := db.QueryRow("PRAGMA user_version").Scan(&version); err != nil {
		t.Fatal(err)
	}
	if version != 99 {
		t.Fatalf("newer database was downgraded to %d", version)
	}
}
