package main

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestMain(m *testing.M) {
	if os.Getenv("GO_WANT_HELPER_PROCESS") == "1" {
		if len(os.Args) > 1 && os.Args[1] == "--version" {
			fmt.Println("LibreOffice Test")
			os.Exit(0)
		}
		var dir, input string
		for i, arg := range os.Args {
			if arg == "--outdir" && i+1 < len(os.Args) {
				dir = os.Args[i+1]
			}
			if strings.HasSuffix(arg, ".docx") || strings.HasSuffix(arg, ".pptx") {
				input = arg
			}
		}
		if dir == "" || input == "" {
			os.Exit(2)
		}
		pdf := []byte("%PDF-1.7\n1 0 obj << /Type /Pages >>\n2 0 obj << /Type /Page >>\n3 0 obj << /Type /Page >>\n")
		if err := os.WriteFile(filepath.Join(dir, strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))+".pdf"), pdf, 0600); err != nil {
			os.Exit(2)
		}
		os.Exit(0)
	}
	os.Exit(m.Run())
}

func contentFixtureDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	for _, name := range []string{"ornek.docx", "ornek.pptx", "ornek-h264.mp4", "ornek-vp9.webm", "ornek.mp3"} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte("test fixture"), 0600); err != nil {
			t.Fatal(err)
		}
	}
	return dir
}

func TestOfficeChecksWithoutSoffice(t *testing.T) {
	t.Setenv("PATH", "")
	result := runLocalContentChecks(context.Background(), contentFixtureDir(t))
	if result.LibreOffice != nil || len(result.Office) != 2 {
		t.Fatalf("office=%+v", result)
	}
	for _, check := range result.Office {
		if check.State != "unavailable" {
			t.Fatalf("check=%+v", check)
		}
	}
}

func TestOfficeCheckCountsPages(t *testing.T) {
	t.Setenv("GO_WANT_HELPER_PROCESS", "1")
	old := sofficeCmd
	sofficeCmd = os.Args[0]
	defer func() { sofficeCmd = old }()
	result := runLocalContentChecks(context.Background(), contentFixtureDir(t))
	if result.LibreOffice == nil || *result.LibreOffice != "LibreOffice Test" || len(result.Office) != 2 {
		t.Fatalf("office=%+v", result)
	}
	for _, check := range result.Office {
		if check.State != "ok" || check.Pages != 2 {
			t.Fatalf("check=%+v", check)
		}
	}
}
