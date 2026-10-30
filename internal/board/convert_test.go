package board

import (
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// TestMain is the fake soffice binary; no extra environment variables are required.
func TestMain(m *testing.M) {
	for _, arg := range os.Args {
		if arg == "--convert-to" {
			var outDir, input string
			for i, value := range os.Args {
				if value == "--outdir" && i+1 < len(os.Args) {
					outDir = os.Args[i+1]
				}
			}
			input = os.Args[len(os.Args)-1]
			switch filepath.Base(input) {
			case "ok.docx":
				_ = os.WriteFile(filepath.Join(outDir, "ok.pdf"), []byte("%PDF-1.7\n1 0 obj<</Type /Page>>endobj\n%%EOF"), 0o600)
			case "bad.docx":
				_ = os.WriteFile(filepath.Join(outDir, "bad.pdf"), []byte("not a pdf"), 0o600)
			case "slow.docx":
				time.Sleep(400 * time.Millisecond)
			}
			os.Exit(0)
		}
	}
	os.Exit(m.Run())
}

func useFakeOffice(t *testing.T) {
	t.Helper()
	oldCmd, oldLimit := sofficeCmd, sofficeTimeout
	sofficeCmd = os.Args[0]
	sofficeTimeout = 2 * time.Second
	t.Cleanup(func() { sofficeCmd, sofficeTimeout = oldCmd, oldLimit })
}

func TestConvertProducesPdf(t *testing.T) {
	useFakeOffice(t)
	for _, tc := range []struct {
		input string
		pages int
	}{
		{"ok.docx", 1}, {"bad.docx", 0}, {"none.docx", 0},
	} {
		t.Run(tc.input, func(t *testing.T) {
			source := filepath.Join(t.TempDir(), tc.input)
			if err := os.WriteFile(source, []byte("test document"), 0o600); err != nil {
				t.Fatal(err)
			}
			pages, err := convertToPDF(context.Background(), source, t.TempDir())
			if (err == nil) != (tc.pages > 0) || pages != tc.pages {
				t.Fatalf("pages=%d, err=%v, want %d", pages, err, tc.pages)
			}
		})
	}
}

func TestConvertTimeout(t *testing.T) {
	useFakeOffice(t)
	sofficeTimeout = 25 * time.Millisecond
	source := filepath.Join(t.TempDir(), "slow.docx")
	if err := os.WriteFile(source, []byte("test document"), 0o600); err != nil {
		t.Fatal(err)
	}
	start := time.Now()
	if _, err := convertToPDF(context.Background(), source, t.TempDir()); err == nil {
		t.Fatal("a timed-out soffice must fail")
	}
	if time.Since(start) > 2*time.Second {
		t.Fatal("timed-out soffice was not killed")
	}
}

func TestConvertMissingBinary(t *testing.T) {
	useFakeOffice(t)
	sofficeCmd = filepath.Join(t.TempDir(), "missing-soffice")
	_, err := convertToPDF(context.Background(), filepath.Join(t.TempDir(), "ok.docx"), t.TempDir())
	if err == nil || strings.Contains(err.Error(), "ok.docx") {
		t.Fatalf("missing binary should fail without exposing a file name: %v", err)
	}
}
