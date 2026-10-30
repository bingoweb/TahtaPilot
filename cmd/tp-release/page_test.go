package main

import (
	"bytes"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

const samplePage = "Before latest\n<!-- AUTO:LATEST -->\nOriginal latest.\n<!-- /AUTO:LATEST -->\n" +
	"<!-- AUTO:STATUS -->\nKeep the status unchanged.\n<!-- /AUTO:STATUS -->\n" +
	"<!-- AUTO:HISTORY -->\nOriginal history.\n<!-- /AUTO:HISTORY -->\nAfter history\n"

func renderTestPage(t *testing.T, template, changelog, latest, date string) string {
	t.Helper()
	dir := t.TempDir()
	templatePath := filepath.Join(dir, "README.md")
	changelogPath := filepath.Join(dir, "CHANGELOG.md")
	outputPath := filepath.Join(dir, "rendered.md")
	if err := os.WriteFile(templatePath, []byte(template), 0600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(changelogPath, []byte(changelog), 0600); err != nil {
		t.Fatal(err)
	}
	var output bytes.Buffer
	err := runCommand([]string{"page", "-template", templatePath, "-changelog", changelogPath,
		"-latest", latest, "-date", date, "-out", outputPath}, func(string) string { return "" }, &output, time.Now)
	if err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(outputPath)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func TestPageLatest(t *testing.T) {
	got := renderTestPage(t, samplePage, "# Yenilikler\n", "0.023", "2026-11-02")
	want := `<p align="center"><b>Son sürüm: 0.023 (Melinda)</b> · 2 Kasım 2026 · <a href="../../releases/latest">İndir</a></p>`
	if !strings.Contains(got, want) || strings.Contains(got, "Original latest.") {
		t.Fatalf("latest release not rendered as specified: %q", got)
	}
	got = renderTestPage(t, samplePage, "# Yenilikler\n", "none", "2026-11-02")
	if got != samplePage {
		t.Fatalf("no latest release should preserve the entire template: %q", got)
	}
}

func TestPageHistory(t *testing.T) {
	var changelog strings.Builder
	changelog.WriteString("# Yenilikler\n\n")
	for n := 1; n <= 11; n++ {
		fmt.Fprintf(&changelog, "## 0.%03d — 2026-11-%02d\n", n, n)
		if n == 11 {
			fmt.Fprintf(&changelog, "- %s\n\n", strings.Repeat("ç", 180))
		} else if n == 10 {
			changelog.WriteString("- First change\n- Second change\n\n")
		} else {
			fmt.Fprintf(&changelog, "- Change %d\n\n", n)
		}
	}
	got := renderTestPage(t, samplePage, changelog.String(), "none", "2026-11-11")
	start := strings.Index(got, "<!-- AUTO:HISTORY -->")
	end := strings.Index(got, "<!-- /AUTO:HISTORY -->")
	if start < 0 || end < start {
		t.Fatal("history markers missing")
	}
	history := got[start:end]
	if !strings.Contains(history, "| Sürüm | Tarih | Yenilikler |") {
		t.Fatalf("missing table header: %q", history)
	}
	if strings.Count(history, "| 0.") != 10 || strings.Contains(history, "| 0.001 |") {
		t.Fatalf("expected only the 10 newest releases: %q", history)
	}
	if !strings.Contains(history, "| 0.010 | 10 Kasım 2026 | First change; Second change |") {
		t.Fatalf("bullet lines must be joined: %q", history)
	}
	if !strings.Contains(history, "| 0.011 | 11 Kasım 2026 | "+strings.Repeat("ç", 159)+"… |") {
		t.Fatalf("long history line must be cut to 160 characters: %q", history)
	}
	if strings.Index(history, "| 0.011 |") >= strings.Index(history, "| 0.010 |") {
		t.Fatalf("newest release must be first: %q", history)
	}
}

func TestPageKeepsTemplateOutsideMarkers(t *testing.T) {
	template := "Preserved header\r\n" + samplePage +
		"<!-- AUTO:SCREENSHOTS -->\n<img src=\"assets/demo.png\">\n<!-- /AUTO:SCREENSHOTS -->\nPreserved footer\r\n"
	got := renderTestPage(t, template, "# Yenilikler\n\n## 0.001 — 2026-11-01\n- First\n",
		"0.001", "2026-11-01")
	if !strings.HasPrefix(got, "Preserved header\r\nBefore latest\n") ||
		!strings.HasSuffix(got, "<!-- /AUTO:SCREENSHOTS -->\nPreserved footer\r\n") ||
		!strings.Contains(got, "<!-- AUTO:STATUS -->\nKeep the status unchanged.\n<!-- /AUTO:STATUS -->") ||
		!strings.Contains(got, "<!-- AUTO:SCREENSHOTS -->\n<img src=\"assets/demo.png\">\n<!-- /AUTO:SCREENSHOTS -->") {
		t.Fatalf("template outside generated markers changed: %q", got)
	}
}
